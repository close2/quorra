//! One open document, and everything the viewer derives from it.
//!
//! Split from [`crate::Viewer`] because the viewer's own job is the *set* of them and the one
//! viewport they share, while everything here is per document: which page is showing, how large
//! it is drawn, and the pixels that showed it last.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use pdf_model::content::{Interpretation, Placed};
use pdf_model::outline::{Outline, Sections};
use pdf_model::page_label::PageLabels;
use pdf_model::view::ViewState;
use pdf_model::{Page, Pages};
use pdf_render::{DisplayList, TargetSpec};
use pdf_syntax::Document;

use crate::command::Zoom;
use crate::viewer::RenderToken;
use pdf_model::action::ImportData;
use pdf_model::view::Pointer;
use pdf_syntax::ObjectId;

mod deferred;
mod destinations;
mod edits;
mod fragments;
mod interpretation;
pub(crate) mod kept;
mod magnification;
pub(crate) mod page_order;
mod pages;
mod past;

pub(crate) use past::thing_of;

pub(crate) use edits::Doing;
pub(crate) use magnification::raster_extent;

/// The zoom a document opens at, where its `/OpenAction` states none.
///
/// Where one does, [`Open::pending_views`] carries it and `apply_view` replaces this on the first
/// settled frame — which is why this is still a mode rather than a number: a document with no
/// opinion should follow the window, and one with an opinion should be obeyed.
const INITIAL_ZOOM: Zoom = Zoom::FitPage;

/// How far one [`Zoom::In`] or [`Zoom::Out`] step moves.
///
/// A quarter larger each press, which is the step every viewer this project's owner uses has
/// converged on. Nothing derives it; it is a choice, and it is written down as one. Public because a
/// host that magnifies by part of a step — a high-resolution wheel's eighth of a notch — states the
/// magnification it wants as a power of it (ADR 2274).
pub const ZOOM_STEP: f32 = 1.25;

/// The smallest and largest magnification a person may reach.
///
/// A bound rather than a limit on stupidity: the pixel budget already refuses a render that is
/// too large, and without this a held-down key would walk the scale into the range where an
/// `f32` transform stops resolving a pixel.
const ZOOM_RANGE: (f32, f32) = (0.02, 64.0);

/// Whether the person has been told what a document says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Report {
    /// Not yet.
    Owed,
    /// Asked for, and the person told that the signatures are being checked: it is said when it is
    /// made (ADR 10232).
    Waiting,
    /// Asked for of a document that names no signature and holds an earlier revision that may: it is
    /// said when it is made, and nothing until then (ADR 10466).
    WaitingUntold,
    /// By [`crate::Command::Report`], or in a viewer this one replaces.
    Said,
}

impl Report {
    /// Whether it was asked for and has not been said.
    pub(crate) const fn waits(self) -> bool {
        matches!(self, Self::Waiting | Self::WaitingUntold)
    }
}

/// How a document came to be opened (ADR 9987).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reached {
    /// A person or a host opened it.
    ByAPerson,
    /// Another document named it and no place in it: a launch action, or a collection's `/D`.
    ByName,
    /// Another document's action named a destination in it.
    AtAPlace,
}

/// Which earlier state of a file a document is shown as.
#[derive(Debug)]
pub(crate) struct EarlierView {
    /// What it is, in words that go on after *the document*.
    pub(crate) how: String,
    /// Whose signature it is the state of, for a window, where it was opened as that.
    pub(crate) signed: Option<crate::ShownAsSigned>,
}

/// Where the question about a change that a certifying signature forbids stands: it is put once in
/// a document that is gone on with (ADR 11520).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Certification {
    /// No such change was gone on with.
    Stands,
    /// What [`Open::asking`] holds is such a change.
    Asked,
    /// The person went on with one.
    GivenUp,
}

impl Certification {
    /// The question the document held was answered, whatever it was about.
    pub(crate) fn answered(&mut self, proceed: bool) {
        if *self == Self::Asked {
            *self = if proceed { Self::GivenUp } else { Self::Stands };
        }
    }
}

/// One document, open.
#[derive(Debug)]
pub(crate) struct Open {
    /// The document as it stands: the file, read with the objects an import of a second file's
    /// pages brought where there are any ([`ViewState::supplement`], [`Self::restand`]).
    /// Immutable, by rule 1: an import or its undo puts another document here (ADR 10082).
    ///
    /// **Shared rather than owned, so that a host may read what page one does not need on a
    /// thread of its own** — [`crate::Preparation`] holds a second handle, and `Document` is
    /// `Sync` (ADR 0260). The core itself still runs on one thread (rule 4): what crosses is a
    /// handle to an immutable file, and what comes back is a value (ADR 1543).
    pub(crate) document: Arc<Document>,
    /// The file as it was opened: [`Self::document`] itself until a page of a second file came.
    pub(crate) opened: Arc<Document>,
    /// The last document that stood with a supplement, so that an undo of a later edit, which
    /// replays the log, does not build it again.
    pub(crate) stood: Option<Arc<Document>>,
    /// What §12.6.4's actions and §8.11's layer switches have changed since it opened.
    pub(crate) view: ViewState,
    /// §12.4.2's labelling ranges, read whole the first time a page other than the opening one
    /// is labelled, or by a [`Preparation`].
    ///
    /// Once rather than per page turn: reading the tree costs one walk, where doing it per page
    /// would put a number-tree walk on every arrow key. Not at the open, because the open labels
    /// one page and a file may state a range per page ([`Self::opening_label`]).
    pub(crate) labels: OnceLock<PageLabels>,
    /// The page the document opened at and its §12.4.2 label, read by one descent of the number
    /// tree (`PageLabels::label_of_one`): the opening announcement names that page by it, and
    /// it is the one label wanted before the page is drawn (review 2309's P09, ADR 9351).
    pub(crate) opening_label: (usize, Option<String>),
    /// §12.3.3's outline, read the first time something asks for it and never on the launch path.
    ///
    /// **Not read when the document opens, because page one does not need it** — `CLAUDE.md`
    /// principle 2's "\[a]nything not needed to show page one is deferred until first use". It is
    /// 35.5 M instructions on ISO 32000-2's 988 items, and the title bar's §12.3.3 section, which
    /// was the reason it was read at open, also needs [`Self::page_indices`] — 65.1 M more, the
    /// whole page tree. [`crate::Preparation`] is how a host has both read off the thread that
    /// draws; a host that does not ask has them read at first use instead — `Query::Outline`, or
    /// the first page turn's section (ADR 1543).
    ///
    /// A [`OnceLock`] rather than a cell, as [`Self::page_indices`] and [`Self::about`] are, so
    /// that the document's state may be read from the thread that draws page one while another
    /// reads it (ADR 1855): the state is consulted there and changed nowhere.
    pub(crate) outline: OnceLock<Outline>,
    /// §7.7.3's whole page tree, placed once: which page each object in it is.
    ///
    /// **The largest single item in a large document's open, and it was being paid again on
    /// every page turn.** [`Outline::section_at`] needs an item's destination resolved to a page
    /// number, and resolving many of them one at a time is a tree walk apiece (ADR 0058), so it
    /// builds this map — 1023 pages of ISO 32000-2, about six milliseconds. The document is
    /// immutable, so the map is a function of the file and the same map every time; held here,
    /// the walk is paid once for as long as the document is open rather than once per arrow key.
    ///
    /// A [`OnceLock`] rather than a field of [`Self::around`], because a document with no
    /// outline never needs it at all — and because the walk is exactly the "full page-tree walk"
    /// `CLAUDE.md` principle 2 says is not on the launch path. Nothing on that path builds it:
    /// the opening announcement states a section only where the outline has already been read
    /// (ADRs 0890, 1543).
    pub(crate) page_indices: OnceLock<BTreeMap<ObjectId, usize>>,
    /// The outline's items by the page each names, resolved once from [`Self::outline`] and
    /// [`Self::page_indices`]: a page turn's section is then a lookup, where it resolved every
    /// item's destination on every turn (review 2497, D11; ADR 4460).
    pub(crate) sections: OnceLock<Sections>,
    /// §12.4.3's threads and beads, read at the first use: a thread followed, the threads asked
    /// for, or an untagged page's drawn text, which the accessibility tree asks for at every build
    /// (review 2388's Y04). A function of the file alone, so one walk serves every turn; read
    /// again where [`Self::document`] is replaced.
    pub(crate) articles: OnceLock<pdf_model::article::Articles>,
    /// How many pages, counting §12.7.8.3.3's imported template pages after the document's own.
    pub(crate) page_count: usize,
    /// What the file says by page as a person's order of the pages has it, where there is one
    /// (ADR 11675).
    pub(crate) in_order: Option<Box<page_order::InOrder>>,
    /// That the pages changed, until a window is told.
    pub(crate) rearranged: Option<page_order::Rearranged>,
    /// Which page is showing, zero-based.
    ///
    /// **Under an arrangement that shows more than one page it is the *current* page**, which is
    /// two things at once and deliberately so: the page every question about "the page being
    /// shown" is answered for, and the page whose row the scroll is measured from. Table 29's
    /// continuous layouts move it as the scroll crosses a row boundary
    /// ([`crate::layout::settle_scroll`]) and nothing on the screen shifts when they do.
    pub(crate) page_index: usize,
    /// Table 29's `/PageLayout`, as it now stands.
    ///
    /// Read from the catalog when the document opens — the entry says the layout "shall be used
    /// when the document is opened", which is an initial state and not a permanent one — and
    /// changed afterwards by [`crate::Command::Layout`], because a reader who cannot leave the
    /// arrangement a file asked for is a reader a file has taken over.
    pub(crate) layout: pdf_model::viewer_preferences::PageLayout,
    /// The arrangement the catalog states, where it states one Table 29 names. Where it does not,
    /// the reader's own stands in the default's place ([`crate::Command::LayoutWhereUnstated`],
    /// ADR 11241).
    pub(crate) stated_layout: Option<pdf_model::viewer_preferences::PageLayout>,
    /// How large the page is drawn.
    pub(crate) zoom: Zoom,
    /// Whether RFC 0008 section 6.5's open sequence has run, which [`crate::Command::Presented`]
    /// asks once for each document (ADR 1602).
    pub(crate) presented: bool,
    /// The document's report, which its first [`crate::Command::Presented`] does not say again.
    pub(crate) report: Report,
    /// How many of the window's players hold a clip associated with each annotation now, as
    /// [`crate::Command::InHand`] tells it: a clip with sound and pictures is in two players'
    /// hands, and it has left the window's only when it has left both (ADR 3889).
    pub(crate) in_hand: BTreeMap<ObjectId, u8>,
    /// What this document's reader answered about its scripts, and the runner standing in until
    /// they did (RFC 0008 section 6.3, ADR 1616).
    pub(crate) consent: crate::scripting::Consent,
    /// How many of the view state's script sentences have gone out as [`crate::Event::Reported`].
    pub(crate) scripts_said: usize,
    /// §12.3.2.1's other two items, waiting for a viewport and a display list to be applied to.
    ///
    /// A destination states a page, a location and a magnification; the page is a property of the
    /// document and is applied at once, while the other two need to know how large the window is
    /// and — for `/FitB`, `/FitBH` and `/FitBV` — what the page's contents cover. Both are known
    /// in `Viewer::settle` and nowhere earlier, so the view waits here until then. ADR 0162.
    ///
    /// **Several, and in order, because Annex O made it possible to state more than one.** A URI's
    /// fragment may say `zoom=150,0,792&view=FitH,500`, and §O.2 requires that both be "processed
    /// and (if required) executed from left to right"; applying them in sequence is what makes
    /// Table 149's null — "the current value of that parameter shall be retained unchanged" — mean
    /// what it says about the value the previous parameter left. Table 29's `/OpenAction` puts at
    /// most one here, so nothing that existed before this list can tell the difference.
    pub(crate) pending_views: Vec<pdf_model::destination::View>,
    /// The point of default user space at the window's top-left corner when a page turn that
    /// carries a view discarded the scroll — the "current value" Table 149's null retains.
    ///
    /// A turn starts the new page at its top, so by the time [`Self::pending_views`] is applied
    /// the scroll that held the reader's position is gone; this keeps it, in the units a
    /// destination's `left` and `top` are stated in, for `apply_view` to take.
    pub(crate) retained_corner: Option<(f32, f32)>,
    /// The magnification, in device pixels per unit, when the same turn discarded the scroll:
    /// the "current value" of the zoom Table 149's null retains, read under the page it was
    /// chosen for, since a fitting mode answers another number on a page of another size.
    pub(crate) retained_magnification: Option<f32>,
    /// The pages Table 197's `/PV` has been raised for and `/PI` not since, in page order: the
    /// pages the window's arrangement shows, as of the last time it was settled.
    pub(crate) visible: Vec<usize>,
    /// What the events of the command being performed may still carry out of the document, in
    /// decoded bytes (ADR 9604).
    pub(crate) allowance: crate::viewer::allowance::Allowance,
    /// The movie annotations whose Table 306 `/Poster` `true` has been raised as
    /// [`crate::Event::Poster`] or said, so that each crosses once while the document is open
    /// (ADR 3609).
    pub(crate) posters_raised: std::collections::BTreeSet<ObjectId>,
    /// The views the reader's jumps left behind and their steps back left ahead (ADR 2805).
    pub(crate) history: crate::history::History,
    /// How far the page is scrolled under the viewport, in device pixels.
    ///
    /// Positive means the content has moved up and left — the top-left of the raster is off the
    /// top-left of the viewport — which is what scrolling down and right does.
    pub(crate) scroll: (f32, f32),
    /// Which way a scroll last moved the view, where nothing has moved it since: the way the page to
    /// be read ahead lies (`doc/questions/A2806`, ADR 10246). A turn, a zoom or a jump leaves none.
    pub(crate) travel: Option<Travel>,
    /// The page point a zoom about the pointer was pointed at, held while the steps go on about
    /// the same point and nothing else moves the page (ADR 2275).
    pub(crate) pointed: Option<magnification::Pointed>,
    /// How many times this document's page has been interpreted.
    ///
    /// What makes a render request stale for a reason other than the page or the resolution: an
    /// edit, a layer switch or a pointer over a rollover appearance all rebuild the display list
    /// *at the same page and the same target*, and without this the scheduler would see a frame
    /// that matched and leave the old picture on the screen.
    pub(crate) revision: u64,
    /// How many times this document's ink has changed — [`crate::RenderRequest::ink`].
    ///
    /// **Not [`Self::revision`], and the difference is the whole of what it is for.** That one
    /// counts *interpretations*, so it moves when a page is interpreted again after leaving the
    /// arrangement and coming back — the same commands, a new number. This one moves only when
    /// [`Self::stale`] says the ink is no longer what it was, which is the one place that decides
    /// it. Two interpretations under the same value of this are the same picture of the same page.
    pub(crate) ink: u64,
    /// What the readings held now were made under, and `None` where none is held. Boxed, because it
    /// is large and opening a document makes room for several of these before a page is read.
    pub(crate) read_under: Option<Box<interpretation::ReadUnder>>,
    /// How many times the view alone made every page read before it a wrong picture at any size it is
    /// drawn at: a change of magnification that switched a layer, by §8.11.4.4's `/Zoom` usage (ADR
    /// 10181), or a turn of the view, which such a page lies the other way for (ADR 11248).
    pub(crate) view_superseded: u64,
    /// How far the view is turned from what the file says of its pages (ADR 11248), which
    /// [`Self::page`] adds to §7.7.3.3's `/Rotate`.
    pub(crate) turned: crate::ViewTurn,
    /// Every page Table 29's arrangement puts in the viewport, in page order.
    ///
    /// **One entry rather than a cache of them, and the bound is the view's rather than
    /// invented.** A cache would need a bound and an eviction rule, and `/PageLayout` supplies both
    /// without anybody choosing a number: what is kept is exactly what is on the screen, and what
    /// is evicted is what has scrolled off it. `crate::layout::MOST` is the only figure, and it
    /// bounds the *arrangement* rather than a cache.
    ///
    /// `SinglePage` — Table 29's default and every document that states nothing — puts one entry
    /// here, which is what this crate has always held.
    pub(crate) on_screen: Vec<OnScreen>,
    /// The page whose files `Query::Attachments` and `Query::ExternalFiles` were last known to
    /// list, and whether it carries any, once that has been asked: what a page turn is compared
    /// with (`Viewer::say_whether_the_files_moved`). `None` until the opening command has ended.
    pub(crate) files_of: Option<(usize, Option<bool>)>,
    /// What `Query::Layers`' answer was last known to rest on, which is what a command's end is
    /// compared with (`Viewer::say_whether_the_layers_moved`). `None` until the opening command
    /// has ended, and for a document with no optional content.
    pub(crate) layers_at: Option<LayersAt>,
    /// How long the page showing has been shown, in seconds — §12.4.4.1's `/Dur` clock.
    ///
    /// Accumulated from [`crate::Command::Tick`] and reset by every page change, because the
    /// clause makes the duration a property of *this* page rather than of the presentation.
    pub(crate) shown_for: f32,
    /// §12.4.4.2's current navigation node, as a position in this page's `/Next` chain.
    ///
    /// > An interactive PDF processor shall maintain a current navigation node.
    ///
    /// `None` is the clause's own other state — "(Otherwise, there is no current node.)" — and is
    /// what every document has while nothing is presenting, because NOTE 3 respects the nodes
    /// "only when in presentation mode". `crate::presentation` is the whole of what moves it.
    pub(crate) node: Option<usize>,
    /// How long the current navigation node has been shown, in seconds — Table 165's `/Dur` clock.
    ///
    /// A second clock beside [`Self::shown_for`] because the standard states two maxima: a page's
    /// `/Dur` advances the page and a node's advances the node.
    pub(crate) node_shown_for: f32,
    /// The clock of each form `XObject` clip playing in a screen annotation's rectangle, by the
    /// annotation: ISO 32000-2 Table 285's clip, whose player is this processor, so the clock is
    /// this crate's and counts [`crate::Command::Tick`]s (ADR 4179). What the page draws is the
    /// view state's [`pdf_model::view::ViewState::form_in`].
    pub(crate) form_clocks: BTreeMap<ObjectId, crate::viewer::FormClock>,
    /// §8.11's group states as presentation mode found them (§12.4.4.2 NOTE 2).
    ///
    /// `None` while nothing is presenting *and* for a presenting document with no `/OCProperties`,
    /// which §8.11.4.2 makes decisive — and the two are the same answer here, because restoring
    /// "no optional content" onto a document that has none changes nothing. What says whether a
    /// presentation is running is the viewer's own mode, never this field.
    pub(crate) saved_groups: Option<pdf_model::optional_content::OptionalContent>,
    /// Which annotation the pointer is interacting with, and how (§12.5.5).
    ///
    /// Kept beside [`Self::view`] rather than read back out of it because the question asked
    /// here is "has this changed", and the answer decides whether the page has to be
    /// interpreted again. Set only for an annotation that *has* the appearance in question:
    /// re-interpreting a page because the cursor crossed a link with one appearance stream
    /// would put 2 000 M instructions on a mouse move.
    pub(crate) pointer: Option<(ObjectId, Pointer)>,
    /// The *link* a press went down on, if the button is still down.
    ///
    /// §12.5.6.5's activation region and nothing wider, because what a release here decides is
    /// whether §12.6's action chain runs. [`Self::pressed_on`] is the same question for
    /// §12.5.1's activation, which belongs to every annotation.
    pub(crate) pressed: Option<ObjectId>,
    /// The annotation a press went down on, whatever its subtype.
    ///
    /// Two fields for two clauses: this one is what §12.5.1 calls activating an annotation — "the
    /// user activates the annotation by clicking it" — and a click is a press and a release on
    /// one thing. Kept apart from [`Self::pressed`] because a link under a stamp is two
    /// annotations and the two clauses answer differently about which one was clicked.
    pub(crate) pressed_on: Option<ObjectId>,
    /// Which annotation the pointer is inside, for §12.6.3's `/E` and `/X`.
    ///
    /// Separate from `pointer` above, which is §12.5.5's *appearance* state and is filtered to
    /// annotations whose picture can change. Table 197's enter and exit are about the cursor
    /// crossing an activation region and say nothing about appearances, so an annotation with
    /// one `/AP` and an `/AA /E` still raises the event.
    pub(crate) inside: Option<ObjectId>,
    /// Which annotation the pointer is over whatever the button, for a hybrid form's
    /// `mouseEnter` and `mouseExit` (XFA 3.3 page 391), which follow the pointer with a button up
    /// or down where `inside` is held back by §12.6.3's first constraint (ADR 2647).
    pub(crate) hovered: Option<ObjectId>,
    /// Which widget holds the input focus, for §12.6.3's `/Fo` and `/Bl`.
    ///
    /// **A press inside a widget's active area gives it the focus, and a press anywhere else
    /// takes it away.** §12.6.3 says what happens *when* an annotation "receives the input
    /// focus" and nothing whatever about how it comes to; that is an interface's business, and
    /// this is the choice every pointing interface makes — the same shape as "a press dragged
    /// off a link does not activate it", which this crate already decides for itself and says so.
    ///
    /// Widgets only *for the events*, because Table 197 says so of both entries. The focus itself
    /// moves through every annotation the page has, because §12.5.1 says "the annotations on a
    /// page" without qualification.
    ///
    /// **And it moves by keyboard as well**: `Command::Focused` is that key's message and
    /// `pdf_model::tab_order` is Table 31's `/Tabs`, all five values.
    pub(crate) focus: Option<ObjectId>,
    /// The marks for removal the file states on each page shown so far, by the page's object.
    pub(crate) marks_in_file: BTreeMap<ObjectId, Vec<ObjectId>>,
    /// The files this document asked its host for and has not been given, each with the action that
    /// waits for it.
    pub(crate) awaited: crate::awaited::Awaited,
    /// The submissions this document had composed that have not ended.
    pub(crate) submitted: crate::submitted::Submitted,
    /// Annex O's `fdf`, which the fragment named and the open asks for last.
    pub(crate) fragment_import: Option<ImportData>,
    /// The documents this one was taken out of by §12.6.4.4's embedded go-to, root first.
    ///
    /// Table 205's `/R /P` names "the parent of the current document", and an embedded file's
    /// parent is the file it came out of — which nothing in the child's own bytes says. So the
    /// parents are kept here, empty for a document a person or a host opened (ADR 2964).
    pub(crate) parents: Vec<Arc<Document>>,
    /// How the document came to be opened, which says how much of its open action is performed.
    pub(crate) reached: Reached,
    /// An edit the document restricts, held until the person answers `Event::Asking`.
    ///
    /// The *ask* level's whole state: resolved already, for [`Done`]'s reason — what goes ahead
    /// on a `yes` is what was asked for at the moment it was asked — and one at a time:
    /// `Command::Answer` carries one bit, so a second question put in the first one's place would
    /// make the reader's `yes` release what they were not asked about, and a held save's
    /// `postSave` would never fire. A second ask is refused out loud while one waits
    /// (`viewer::editing::ask`, ADR 8416). `Command::Answer` takes it, and a `no` drops it without
    /// a word.
    pub(crate) asking: Option<Held>,
    /// How far the question about a change that a certifying signature forbids has come.
    pub(crate) certification: Certification,
    /// The embedded files a person reached whose crypt filter wants a key this document opened
    /// without (ISO 32000-2 §7.6.6 Table 25's `EFOpen`), held while the credential is asked for.
    ///
    /// Several at once, because one click can carry several files and one answer authorizes the
    /// filter for all of them; one prompt stands for the lot. `Command::Open` under this name with
    /// the credential takes them, and a reopen without one drops them with the document it
    /// replaces (`viewer::authorizing`).
    pub(crate) authorizing: Vec<Withheld>,
    /// Which earlier state of another document this one is, where it was opened as one: *as* a
    /// signature *signed it* (`doc/questions/A1198`, ADR 3992), or *as it was after* a save (ADR
    /// 11332).
    ///
    /// `Some` makes the document read-only: every edit and every save is refused, because what
    /// it shows is the document as it stood then and nothing after.
    pub(crate) signed_view: Option<EarlierView>,
    /// Where the states of [`Self::opened`] end, once somebody asked.
    pub(crate) ends: OnceLock<Vec<usize>>,
    /// The sheet of a print operation that has been granted, or nothing.
    ///
    /// **`Some` is §8.11.4.5's "duration of the print operation"**, and the two things that end
    /// it are `crate::Printing::Finish` and the document closing. While it stands,
    /// [`Self::view`]'s purpose is `Purpose::Print` and its paper is this sheet, so every page
    /// of this document — the ones a printer asks for and the ones on the screen — is interpreted
    /// for paper. `crate::Query::PrintPage` answers nothing without it, which is what keeps
    /// §7.6.4.2's bit 3 a question `crate::Command::Print` asked rather than one a readback
    /// walked around. ADR 1180.
    pub(crate) printing: Option<crate::Sheet>,
    /// What this document departs from the window's restriction levels in.
    ///
    /// **The scope a viewer-wide policy could not express** (ADR 1145): a reader who wants to be
    /// asked before text leaves *this* file has said nothing about the next file they open, and a
    /// window-wide level set for one document is a level every other document then answers to.
    /// `crate::RestrictionOverride::NONE` until [`crate::Command::Restrict`] says otherwise, so a
    /// document that was never overridden is the window's policy exactly.
    ///
    /// **It lives here, which is what makes it end when the document does.** A second document
    /// opened in the same window has its own `Open` and therefore its own nothing, which is ADR
    /// 0604's rule for the window read the other way round: the window keeps its policy for its
    /// whole life, and a departure from it keeps the document's.
    pub(crate) restrictions: crate::RestrictionOverride,
    /// Everything a person has changed, in the order they changed it.
    ///
    /// The log `CLAUDE.md`'s rule 1 asks for: the document is immutable, so an edit is an entry
    /// here and never a change to the file. Undo and redo *are* this log — which is why they
    /// belong in the core rather than being reimplemented by every host — and §7.5.6's
    /// incremental update is a pure function of it.
    pub(crate) log: Vec<Done>,
    /// How many entries of [`Self::log`] are in effect.
    ///
    /// Everything before the cursor has been applied; everything after it has been undone and
    /// may be redone. A new edit truncates the tail, which is what a single log with a cursor
    /// means and what every editor does.
    pub(crate) cursor: usize,
    /// What the document did to its own fields, by the entry of [`Self::log`] it stands after:
    /// what its opening set, a script's value, a reset, an import's values. A replay puts each
    /// where it stood (ADR 10051).
    pub(crate) beside: edits::Beside,
    /// The button field whose last value the reader's level refused, so that the click it was part
    /// of performs nothing (ADR 10147).
    pub(crate) refused_turn: Option<pdf_model::view::QualifiedName>,
    /// The act that gave a field its value last, apart from any click: a window that turns a page's own
    /// box sends its value first and the press behind it, and the press is then that act's.
    pub(crate) value_given: Option<u64>,
    /// The act the mouse button went down in, where the press was the second half of one that turned
    /// the box: its release is the third (ADR 10319).
    pub(crate) turned_by_the_press: Option<u64>,
    /// What the host has been told of the unsaved mark, and is still to say of the last save.
    pub(crate) mark: UnsavedMark,
    /// What is selected: two [`Spot`]s, each a page and an offset into that page's readback.
    ///
    /// **The page is here because Table 29's continuous layouts show several pages**, and it is on
    /// *both* ends because a drag may cross a row boundary. With one page on the screen the page a
    /// selection belongs to is always the current one, so a page turn could end a selection; but
    /// a scroll that crosses a row boundary changes the current page without a person having done
    /// anything to
    /// what they had selected, so the rule is the honest one: a selection lives while the pages
    /// it covers are on the screen.
    pub(crate) selection: Option<Chosen>,
    /// A selection to make once the page it names has been interpreted, and which page that is.
    ///
    /// **Only a search sets this**, and it exists because the two rules about a selection and a
    /// page turn are both right and disagree here: a range is into *one page's* readback, so
    /// `settle` ends a selection when the page turns, and a search's occurrence is a range into
    /// the page it is turning **to**. The one is a stale statement and the other is the point of
    /// the command, and the difference is which side of the turn it was made on — which is what
    /// this field records. The same shape [`Self::pending_views`] uses for §12.3.2.1's
    /// magnification, and for the same reason: it waits for the page.
    pub(crate) pending_selection: Option<Chosen>,
    /// The page everything on which is to be selected once it has been read: a person asked while a
    /// host read it on a thread of its own ([`Viewer::read_out`](crate::Viewer::read_out)).
    ///
    /// Apart from [`Self::pending_selection`], because that one brings its page's word into view and
    /// this one moves nothing. The next selection of any kind, and the page's leaving the screen, end it.
    pub(crate) selects_all_of: Option<usize>,
    /// The document-wide search in progress, if one is.
    ///
    /// Kept beside the selection rather than inside it because a search is a *plan* — which pages
    /// are still to be read, and from where — while the selection is the one occurrence it has
    /// arrived at. `None` between searches, which is every moment nobody is looking for anything.
    pub(crate) searching: Option<crate::search::Searching>,
    /// Table Annex O.3's `ef`, waiting to be handed to the host: §7.7.4's tree key it named, and
    /// the rest of the fragment that belongs to the file rather than to this document.
    ///
    /// The same shape [`Self::searching`] has and for the same reason — a fragment parameter whose
    /// work is not this type's — except that this one is finished as the document opens rather
    /// than pumped: the bytes are already in the file, so `Viewer::open` takes this and pushes
    /// `Event::Extracted`. `None` for every fragment that names no embedded file, which is every
    /// fragment anybody writes.
    pub(crate) opening_file: Option<OpeningFile>,
    /// Table Annex O.4's `highlight`, one entry per time the fragment stated it.
    ///
    /// A *list* because §O.2 makes a fragment a sequence of parameters and states no rule against
    /// two of these, and because each is measured against the page that was showing when it was
    /// read — `#page=3&highlight=…&page=7&highlight=…` names a rectangle on each of two pages, and
    /// a single field could only have kept the last. Emptied by nothing: the annex says a document
    /// is *opened* with the rectangle highlighted, so it is a property of how this document was
    /// opened rather than of what a person is doing, and nothing in this vocabulary asks for it
    /// to be taken away.
    pub(crate) highlights: Vec<Highlighted>,
    /// The readback of pages this document has already been read, under a byte budget.
    ///
    /// What a document-wide search costs is interpreting pages nobody is looking at, and ADR 0250
    /// threw each one away as soon as the needle had been compared against it. This keeps them —
    /// the readback alone, never the display list — so that a second search over the same ground
    /// is a string comparison rather than a thousand interpretations. `crate::readback::BUDGET`
    /// is the ceiling and [`Self::stale`] is the one place that takes a page out for what changed.
    pub(crate) readbacks: crate::readback::Readbacks,
    /// §9.6's fonts this document's pages have already loaded, under a byte budget.
    ///
    /// **Beside the document rather than inside `interpret`**, which is where ADR 0256 put the
    /// readback and for the same reason: `pdf_model::content::interpret_with_fonts` is still a
    /// pure function of a document, a page and a view state, and a cache changes what that costs
    /// rather than what it says. What is different from the readback is the *direction* — this
    /// one is an input to the interpretation rather than an output of it — which is why it is
    /// passed in rather than filled from the answer. `pdf_model::FONT_BUDGET` is the ceiling.
    ///
    /// **[`Self::stale`] deliberately does not empty it.** Everything that makes a display list
    /// stale is a move of the *view state* — a layer switched, a value typed, an appearance under
    /// the pointer — and a loaded font is a function of the document alone, so a font that was
    /// right before the layer switch is right after it. Dropping it there would make every layer
    /// switch re-read the page's font programs for no change in any answer.
    ///
    /// **Shared rather than owned** so that a page turn's read can run on a host's thread while
    /// this document goes on answering on its own ([`crate::ReadOut`], ADR 2344); the cache locks
    /// per lookup and per insertion, never for an interpretation.
    pub(crate) fonts: Arc<pdf_model::FontCache>,
    /// ISO 32000-2 §8.10.4's target documents, as [`crate::Command::References`] supplied them.
    ///
    /// Empty for every document a host said nothing about, which is every document by default.
    /// Shared with every other open document rather than parsed per document: the files are the
    /// *reader's* policy, and re-opening them once per tab would parse one PDF several times to
    /// reach the same answer. Replaced wholesale when the command arrives again.
    pub(crate) references: Arc<pdf_model::reference::Supply>,
    /// How many objects lost to a damaged object stream this document has already been told about.
    ///
    /// §7.5.7's losses are discovered when an object inside such a stream is first asked for,
    /// which is *after* the document opened — nothing expands an object stream until something
    /// needs one, and `CLAUDE.md`'s startup rule is why. So the sentence cannot be said once at
    /// open and be true; it is said whenever the count grows, and this is what stops it being
    /// said twice. Host state deliberately: putting it in the page's report would make
    /// `pdf_model::interpret` depend on which pages had been read before it. ADR 0366.
    pub(crate) losses_said: usize,
    /// Whether the reader's refusal to scan this file has been said.
    ///
    /// The same shape as [`Self::losses_said`] for the same reason: a scan is what the reader
    /// runs when the cross-reference table is disproved by an object it names, and that can
    /// happen at any page — so `pdf_syntax::Document::scan_refused` becomes `Some` whenever it
    /// does, and the sentence is said once, when it first is. ADR 0812.
    pub(crate) scan_refusal_said: bool,
    /// The classes of repair the reader made in this file whose sentence has been said.
    ///
    /// The same shape as [`Self::losses_said`] for the same reason: a repair is recorded when
    /// the reader makes it, which is whenever a page first reaches the broken part, so each
    /// class is said once, the first time a page's install finds it in the document's log
    /// (`crate::notes::repairs`, ADR 3541).
    pub(crate) repairs_said: std::collections::BTreeSet<&'static str>,
    /// The bounds of the reader's own this file ran past whose sentence has been said, by name:
    /// [`Self::repairs_said`]'s shape and its reason (`crate::notes::cuts`, ADR 9717).
    pub(crate) cuts_said: std::collections::BTreeSet<&'static str>,
    /// What the *document* says about itself, worded the first time somebody asks for it.
    ///
    /// **Off the launch path on purpose, and the reason is a measurement.** [`crate::notes::about`]
    /// answers clauses about the file rather than about any page, and §12.8's is the
    /// expensive one: a signed document's report reads the signed byte ranges and digests them
    /// twice, which on `doc/pdf.js/test/pdfs/xfa_filled_imm1344e.pdf` — three megabytes, one page —
    /// took a `Command::Open` from 99 KiB and 26 read calls to 1304 KiB and 118, and from 1.80 M
    /// instructions to 47.6 M. `CLAUDE.md` principle 2 says "\[a]nything not needed to show page one
    /// is deferred until first use", and none of those eight sentences is needed to draw a page.
    ///
    /// So [`crate::Command::Report`] is what asks, and this is what makes asking twice cost once.
    /// ADR 1044.
    pub(crate) about: OnceLock<crate::notes::About>,
    /// What was found for the marks beside the page.
    pub(crate) signatures: crate::signature_marks::Found,
    /// Whether a window is to keep room for a line about this document ([`crate::facts::foreseen`]),
    /// once asked. The thread that draws page one early and the window that takes the document in
    /// both ask, and both are to be told the same: the early drawing is made for the window's size.
    pub(crate) foreseen: OnceLock<bool>,
    /// The signatures that earlier revisions of the file name, once looked for: a function of the
    /// file alone, so a report judged anew under another policy does not look again (ADR 10466).
    pub(crate) earlier: Arc<OnceLock<pdf_signature::signature::EarlierSignatures>>,
    /// How often what [`Self::about`] is judged under has changed, so that a report made beside the
    /// document under an older policy is told from one made under this one (ADR 10232).
    pub(crate) judged: u64,
    /// The [`Preparation`]s that make the report and have not been handed back.
    pub(crate) reporting: Arc<()>,
    /// Every file the document carries, once a person opened the list of them
    /// ([`crate::Viewer::look_at_every_file`]); `None` until then.
    pub(crate) every_file: Option<EveryFile>,
    /// The copies of its signatures' policy documents a host fetched and handed back, at most one
    /// for each copy [`crate::notes::About::published`] lists (ADR 2624).
    pub(crate) policy_copies: Vec<crate::notes::FetchedCopy>,
    /// The CRLs and OCSP responses a host fetched from the locations
    /// [`crate::notes::About::revocation`] names and handed back, at most one for each location
    /// (ADR 4201).
    pub(crate) revocation_fetched: Vec<crate::notes::FetchedRevocation>,
    /// Whether the reader asked for [`Self::revocation_fetched`] to be written into §12.8.4.3's
    /// store, which every save from then on does ([`crate::Command::SaveRevocation`], ADR 4215).
    pub(crate) revocation_stored: bool,
    /// The pages kept off the screen: the one just left and the one read ahead (ADRs 4227, 4228).
    pub(crate) kept: kept::Kept,
    /// The pages a host said are not to be read ahead ([`crate::Viewer::read_nothing_ahead_of`]).
    pub(crate) not_ahead: Vec<usize>,
}

/// The files of a whole document, asked for and perhaps read.
#[derive(Debug)]
pub(crate) struct EveryFile {
    /// The document asked about: an import puts another in its place, which is asked about anew.
    pub(crate) of: Arc<Document>,
    /// Whether a [`Preparation`] took the reading. Once only, so that a thread that ended without an
    /// answer leaves the shorter list standing and is not started for ever.
    pub(crate) taken: AtomicBool,
    /// What was found.
    pub(crate) found: Vec<pdf_model::attachment::everywhere::Found>,
}

/// Which way a scroll moves the view over a continuous arrangement ([`Open::travel`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Travel {
    /// Toward the document's first page.
    Up,
    /// Toward its last.
    Down,
}

/// One end of a selection: a page, and a byte offset into that page's readback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot {
    /// The page whose readback the offset is into, zero-based.
    ///
    /// **First, and that is what makes the derived ordering the document's own.** Two spots
    /// compare by page and then by offset, which is the order the pages are read in and the
    /// order [`Chosen::ordered`] needs; deriving it is what stops a second opinion about
    /// "before" from existing.
    pub(crate) page: usize,
    /// How far into that page's readback, in bytes.
    pub(crate) offset: usize,
}

/// What is selected: where the drag anchored, and where its moving end is now.
///
/// Anchor first, then where the pointer is now — in that order rather than sorted, because a
/// selection dragged backwards is a selection, and which end moves is the difference between
/// extending it and starting again.
///
/// **Both ends name a page**, and that is the whole of what a selection crossing a page boundary
/// needs in this crate. Each offset is into *one* page's readback, because the standard offers no
/// offset a selection could be a range of. ISO 32000-2 §9.4.1 says of the text matrix, the text
/// line matrix and the text
/// rendering matrix that they
///
/// > may be specified only within a text object and shall not persist from one text object to the
/// > next
///
/// so text has no continuous position even between two text objects of *one* page, let alone
/// across pages, and §12.4.2's page indices are the only sequence there is. So this is a pair of
/// `(page, offset)` rather than one number, and a pair composes across a boundary where a number
/// could not exist. Table 29's continuous arrangements put several pages on the screen at once,
/// so a drag from one to the next is an ordinary gesture rather than an exotic one, and refusing
/// it would leave the second page's half of a paragraph unselectable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Chosen {
    /// Where the drag anchored.
    pub(crate) from: Spot,
    /// Where its moving end is.
    pub(crate) to: Spot,
}

impl Chosen {
    /// A range inside one page, which is what a search finds and what `Selection::All` is.
    pub(crate) const fn in_page(page: usize, range: (usize, usize)) -> Self {
        Self {
            from: Spot {
                page,
                offset: range.0,
            },
            to: Spot {
                page,
                offset: range.1,
            },
        }
    }

    /// The two ends in the order the pages are read in, rather than in the order they were made.
    pub(crate) fn ordered(self) -> (Spot, Spot) {
        if self.from <= self.to {
            (self.from, self.to)
        } else {
            (self.to, self.from)
        }
    }

    /// Whether anything at all is selected.
    ///
    /// A press makes an empty selection so that the drag after it has an anchor, and an empty
    /// selection highlights nothing and is not one a person can see.
    pub(crate) fn empty(self) -> bool {
        self.from == self.to
    }
}

/// What the list of layers rests on: ISO 32000-2 §8.11.4.3's `/Order` is the document's and stands,
/// and these three move under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LayersAt {
    /// Every group the list names, in its order, with the state it stands at.
    pub(crate) states: Vec<(ObjectId, Option<bool>)>,
    /// The pages on the screen, where Table 99's `/ListMode` is `VisiblePages`, and nothing under
    /// `AllPages`, whose list is the same on every page.
    pub(crate) pages: Vec<usize>,
    /// Whether the reader's level has Table 99's `/Locked` stand, which is whether a locked
    /// group's switch is offered.
    pub(crate) locks_stand: bool,
}

/// One page of Table 29's arrangement, as far as it has got towards the screen.
///
/// Everything that used to be four fields of [`Open`] describing *the* page — its object, its
/// interpretation, the render outstanding for it and the pixels a host handed back — with the
/// page itself beside them, because an arrangement has several and each is at a different stage.
#[derive(Debug)]
pub(crate) struct OnScreen {
    /// Which page, zero-based.
    pub(crate) page: usize,
    /// The page itself, kept rather than looked up again.
    ///
    /// **`Pages::get` is a walk of the page tree**, and on ISO 32000-2's thousandth page that is
    /// 3.8 ms. Hit-testing a link asks for the page on every pointer move and the geometry is
    /// asked for on every frame, so looking it up each time put several milliseconds of tree
    /// walking on paths a person drives with a mouse (ADR 0124).
    ///
    /// Kept *beside* [`Self::interpreted`] rather than inside it, and that is the whole subtlety:
    /// the display list is thrown away whenever the page's ink changes — a layer switched, a
    /// value typed, §12.5.5's appearance following the pointer — and the *page* has not changed
    /// at any of those. A cache tied to the display list's lifetime would be empty exactly when
    /// a press asks what it landed on, which is how the first version of this failed.
    pub(crate) object: Page,
    /// Where its raster's top-left corner sits in the viewport, in device pixels.
    ///
    /// Recomputed by `Viewer::settle` from [`crate::layout::place`] every time anything moves, so
    /// that a question asked between two commands is answered against the arrangement on screen.
    pub(crate) origin: (f32, f32),
    /// The raster this page occupies at the current magnification, in device pixels.
    ///
    /// Kept beside the origin because the two together are what a hit test needs, and because
    /// recomputing it per pointer move would be [`raster_extent`] on a path a person drives with
    /// a mouse.
    pub(crate) raster: (u32, u32),
    /// Its drawing commands, once it has been interpreted.
    pub(crate) interpreted: Option<Interpreted>,
    /// What §12.5.3's annotations could be re-placed from, for a page the clause is about.
    ///
    /// `None` for every page whose display list the magnification cannot change, which is all but
    /// the pages carrying a `NoZoom` annotation. Kept **beside** [`Self::interpreted`] rather than
    /// inside it, because the two have different lifetimes and that is the whole point of it: a
    /// zoom throws the display list away and keeps this, which is what turns a wheel notch from an
    /// interpretation of the page into a re-run of its annotations (ADR 0777).
    ///
    /// **And for a page a person is working in** ([`Self::worked_in`]), whose annotations a value
    /// typed or the pointer over a button has drawn again from here (ADR 11264).
    ///
    /// **It is dropped by [`Open::stale`] and only there**, where what changed is something the
    /// content half was read under: a layer, what the output is for. What is said of an annotation
    /// is no part of it.
    pub(crate) replaceable: Option<Replaceable>,
    /// Whether an annotation of the page has changed since it came onto the screen, so that a
    /// reading of the page keeps its content half: the next letter is likely to follow.
    ///
    /// Not before the first change, because what is kept is a second copy of the page's list, and a
    /// page nobody works in — every page a document opens at — has no use for one.
    pub(crate) worked_in: bool,
    /// The [`Open::ink`] [`Self::interpreted`] was read under, where the page was read under another
    /// state of the document, or another magnification it depends on, than the one it stands at —
    /// `None` where the reading is of the page as it stands, and where there is none.
    ///
    /// **Only a read made beside other commands leaves one** (`Viewer::anticipated`, ADR 10181): what
    /// it read is shown as it was, and the page is read once more. Until then the state moving on
    /// drops nothing here, because the picture is no older than it already was and the page with none
    /// would be ground. **But for a zoom that would show a mark wrong** ([`Behind::fixed`],
    /// [`Open::view_superseded`]), which takes the reading as it takes a present one's.
    pub(crate) behind: Option<Behind>,
    /// Which interpretation of this page [`Self::interpreted`] holds.
    ///
    /// What makes a frame stale for a reason other than the resolution: an edit, a layer switch
    /// or a pointer over a rollover appearance all rebuild the display list at the same page and
    /// the same target. Taken from [`Open::revision`], which counts interpretations across the
    /// document, so that two pages never collide on a number.
    pub(crate) revision: u64,
    /// The resolution and revision the host last drew, whichever tier it is.
    ///
    /// Separate from [`Self::frame`] because a tier-2 host hands back no pixels: it draws onto
    /// its own surface and says so, and without this the scheduler would see nothing on the
    /// screen and ask for the same frame again, for ever.
    pub(crate) shown: Option<(TargetSpec, u64)>,
    /// The pixels a tier-1 host handed back, row-major RGBA with no padding.
    ///
    /// What they were drawn *into* is [`Self::shown`], which is what makes them stale when the
    /// magnification changes — one statement rather than two that have to agree.
    pub(crate) frame: Option<crate::PagePixels>,
    /// The render that is outstanding for this page, if one is.
    pub(crate) pending: Option<Pending>,
    /// The magnification, as its bits, and the interpretation this page was last refused at —
    /// so that a refusal is said once for the view it is about, and again only when the view or
    /// the page changes rather than at every command that settles (ADR 1892).
    pub(crate) refused: Option<(u32, u64)>,
}

/// §7.11.4's file Annex O's `ef` parameter named, and the fragment that belongs to it.
///
/// Two fields rather than two state fields on [`Open`], because they are one instruction: Table
/// Annex O.3 says the processor "shall open the embedded file … identified by name" and then that
/// "\[a]ny remaining parameters after this parameter apply to the selected embedded file", so a name
/// without its remainder would open the right file at the wrong place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpeningFile {
    /// §7.7.4's `/EmbeddedFiles` key the fragment named, as text.
    pub(crate) name: String,
    /// The rest of the URI's fragment, undecoded — `pdf_model::fragment::Fragment` stopped there.
    ///
    /// `None` where `ef` was the last parameter: the file is opened and nothing is said about
    /// where in it.
    pub(crate) fragment: Option<String>,
}

/// One rectangle ISO 32000-2 Annex O's `highlight` parameter named, and the page it named it on.
///
/// Table Annex O.4: "Open the document with the specified rectangle highlighted." The rectangle is
/// kept in **default user space**, normalised, rather than in device pixels: the window it will be
/// drawn in has not been resized yet when a fragment is read, and a magnification or a scroll
/// afterwards must not move it off the ink it points at. `Viewer::query` maps it the same way
/// §12.5.1's focus ring and §12.5.6.14's popups are mapped, through the one arithmetic ADR 0118
/// keeps in one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Highlighted {
    /// Which page, zero-based — the one the fragment had selected when it stated the rectangle.
    ///
    /// §O.2's left-to-right rule is what makes this a page rather than a document-wide rectangle:
    /// each row of Table Annex O.4 measures "from the top left corner of the page", and which page
    /// that is depends on the parameters before it — the same dependence the annex spells out for
    /// `comment` in a NOTE.
    pub(crate) page: usize,
    /// `[x0, y0, x1, y1]` in default user space, normalised so that the first corner is the lower
    /// left as the page's own coordinates count.
    pub(crate) rect: [f32; 4],
}

/// One thing a person did, **resolved**, as the log records it.
///
/// Not [`crate::Edit`], and the difference is the whole reason this type exists: an `Edit` is
/// what a host *asks for* and this is what was done. `Edit::Markup` names its target as "what is
/// selected", which is a fact about the moment the command arrived — a replay after the selection
/// moved would mark up something else — so [`crate::Viewer`] resolves it to the page and the
/// quadrilaterals before it reaches the log. Undo and redo replay this, and a replay has to
/// produce what happened rather than what was requested.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Done {
    /// §12.7.4's value, by the field's fully qualified name.
    SetField {
        /// §12.7.4.2's name.
        field: pdf_model::view::QualifiedName,
        /// The value: characters, §12.7.5.4's chosen options, or nothing.
        value: pdf_model::view::Entered,
        /// Whether the reader's level let this fill past Table 227's `ReadOnly`, as it stood when
        /// the edit was made, so that a replay after the level changed reaches what happened
        /// rather than what the new level would allow (ADR 4007).
        past_read_only: bool,
    },
    /// §12.7.4.3's commit of what was typed into a field: Table 199's `/K` in its commit form,
    /// then `/V`, then Table 224's `/CO` (ADR 1592).
    ///
    /// An entry of its own because a replay rebuilds the view from the log alone: a commit left
    /// out of it would come undone at the next edit to any field, and the formatted value with it.
    /// The outcome is a function of the entries before it, so a replay reaches the same one — an
    /// accepted value accepted again, a refused one put back again.
    CommitField {
        /// §12.7.4.2's name.
        field: pdf_model::view::QualifiedName,
    },
    /// What was typed into a field since its last commit, abandoned: a person pressed Escape,
    /// XFA 3.3 page 402's example of a value "not committed" (ADR 2756).
    ///
    /// An entry of its own for [`Done::CommitField`]'s reason: the typing is in the log as
    /// [`Done::SetField`] entries, and a replay without this one would put it back.
    AbandonField {
        /// §12.7.4.2's name.
        field: pdf_model::view::QualifiedName,
    },
    /// §12.7.5.3's file-select control, filled with the file a person chose.
    ///
    /// The bytes are shared rather than copied, for [`Done::Attach`]'s reason: the log, an undo
    /// and a redo hold this one file and a replay hands it to `ViewState::choose_file` again.
    ChooseFile {
        /// §12.7.4.2's name.
        field: pdf_model::view::QualifiedName,
        /// Table 231 bit 21's "pathname of a file", which is what the field's text becomes.
        pathname: String,
        /// The contents §12.7.6.2 submits.
        bytes: pdf_model::attachment::filing::Payload,
        /// Table 44's media type, where the host knew one.
        mime: Option<String>,
        /// [`Done::SetField`]'s, for the pathname the fill writes (ADR 4007).
        past_read_only: bool,
    },
    /// §12.5.6.23's marks, each a page and quadrilaterals in **default user space**, resolved for
    /// [`Self::Markup`]'s reason: a replay marks what was marked, whatever is selected by then.
    Redact {
        /// One entry for each mark, in page order.
        places: Vec<(ObjectId, Vec<[f32; 8]>)>,
        /// What will be painted there.
        fill: pdf_model::view::MarkFill,
        /// The words there, or nothing for an area.
        words: String,
    },
    /// Every mark of this session taken back.
    DiscardRedactions,
    /// §12.5.6.10's markup, over quadrilaterals in **default user space**.
    Markup {
        /// The pages it was added to, in page order, each with the quadrilaterals of its own
        /// part of the selection: `Page::id` and Table 182's `/QuadPoints`, one entry per run of
        /// a line.
        ///
        /// **A list because a selection crosses page boundaries**, and the standard rather than
        /// convenience is what makes it a list. ISO 32000-2
        /// §12.5.2:
        ///
        /// > A given annotation dictionary shall be referenced from the Annots array of only one
        /// > page.
        ///
        /// and Table 182 states §12.5.6.10's `/QuadPoints` "in default user space", which is a
        /// page's. So a mark-up over a selection spanning two pages **shall** be two annotations
        /// and cannot be one shared between them — and they are one `Done` rather than two so that
        /// the gesture undoes in one, which is what a person who made one drag means by undo.
        pages: Vec<(ObjectId, Vec<[f32; 8]>)>,
        /// Which of the four.
        kind: pdf_model::view::Markup,
        /// Table 166's `/C`.
        colour: [f32; 3],
    },
    /// §12.5.6.6's free text annotation, over a rectangle in **default user space**.
    FreeText {
        /// The page it was added to, which is `Page::id`.
        page: ObjectId,
        /// Table 166's `/Rect`, mapped out of the viewport the drag was measured in.
        rect: [f32; 4],
        /// The colour of the text, which Table 177's `/DA` carries.
        colour: [f32; 3],
    },
    /// What a person said of the document itself (ADR 11314).
    SetInformation {
        /// The entry's key.
        key: String,
        /// Its value, or `None` where it goes.
        value: Option<String>,
    },
    /// A property taken out of the document's metadata packet.
    TakeOutMetadata {
        /// Which.
        name: pdf_model::xmp::Name,
    },
    /// §12.5.6.6's `/Contents`, on an annotation an earlier entry of this log added **or on one
    /// the file itself states**.
    ///
    /// **The object is stable across a replay**, which is what lets the log name one at all:
    /// `ViewState::add_free_text` allocates from the document's own highest number plus however
    /// many annotations have been added, and a replay adds the same ones in the same order. The
    /// file's own annotation needs no such argument — its object number *is* its identity.
    SetFreeText {
        /// The annotation.
        annotation: ObjectId,
        /// What it now says.
        text: String,
    },
    /// §12.5.6.4's note, retyped: Table 166's `/Contents` of a text annotation the file states.
    SetNoteText {
        /// The note.
        annotation: ObjectId,
        /// What it now says.
        text: String,
    },
    /// §7.11.4's file, put into one of §7.11.4.1's homes — the page and the rectangle resolved,
    /// where the home is a page, out of the viewport the point was measured in.
    ///
    /// The bytes are shared rather than copied, because the log, an undo and a redo all hold
    /// this one file and a replay hands it to `ViewState::attach` again.
    Attach {
        /// What, and where.
        filing: pdf_model::view::Filing,
    },
    /// §7.11.4's file, taken out by the name it is filed under.
    Detach {
        /// The `/EmbeddedFiles` key.
        name: String,
    },
    /// §12.5.6.4's note, at a point in **default user space** on a page.
    ///
    /// The note and its window take the next two numbers `ViewState::allocate` hands out, which a
    /// replay hands out again in the same order, so an entry after this one may name either.
    Note {
        /// `Page::id`.
        page: ObjectId,
        /// The icon's upper-left corner.
        at: [f32; 2],
        /// Table 166's `/Contents`.
        text: String,
    },
    /// Table 172's reply to an annotation.
    Reply {
        /// The annotation answered.
        to: ObjectId,
        /// Table 166's `/Contents`.
        text: String,
    },
    /// §12.5.6.3's state, set for the reader.
    State {
        /// The annotation whose state is set.
        to: ObjectId,
        /// Table 174's state.
        state: pdf_model::view::CommentState,
    },
    /// An annotation deleted, with its popup and its thread.
    Delete {
        /// The annotation named.
        annotation: ObjectId,
    },
    /// An annotation moved, by a distance in the page's **default user space**.
    Move {
        /// The annotation moved.
        annotation: ObjectId,
        /// The translation.
        by: [f32; 2],
    },
    /// An annotation resized, to a rectangle in the page's **default user space**.
    Resize {
        /// The annotation resized.
        annotation: ObjectId,
        /// The new rectangle, `[x0, y0, x1, y1]`.
        to: [f32; 4],
    },
    /// One thing done to several comments.
    Comments {
        /// The comments.
        annotations: Vec<ObjectId>,
        /// What is done to each.
        deed: crate::command::CommentDeed,
    },
    /// Something done to pages, each named by what it is wherever it stands (ADR 11675).
    Pages {
        /// Which.
        pages: Vec<pdf_model::page_order::PageSource>,
        /// What.
        deed: pdf_model::page_order::PageDeed,
    },
    /// §12.7.8.3.4's annotations of an import the reader's level let through, each replacing the
    /// page's annotation of the same Table 166 `/NM` (ADR 8357).
    ///
    /// Logged after `ViewState::import` placed them, as [`Self::CommitField`] is after its commit,
    /// and replayed by `ViewState::place_imported` alone: the import's field values are kept in
    /// [`Open::beside`] after this entry and its template pages are the view's, so placing the
    /// annotations is the whole of what the entry has to do again. The data is shared, for
    /// [`Self::Attach`]'s reason.
    Import {
        /// The form data, as read.
        data: Arc<pdf_model::forms_data::FormsData>,
    },
    /// What a person set off that moved the fields and is no edit: a button's reset or import, or
    /// a script it ran.
    ///
    /// A step to undo, whose whole effect is what [`Open::beside`] holds after it (ADR 10051).
    Acted,
    /// An earlier line of the list taken out by itself, with what came after it left standing.
    ///
    /// **An entry of its own rather than a hole in the log**, so that an undo puts the line back:
    /// no change is without its undo (ADR 10840, point 5). A replay passes over the entries between
    /// the two moments, and gives out the numbers they gave (ADR 11257).
    TakeOut {
        /// The moment before the line.
        from: crate::Moment,
        /// The moment after it, which is its name in the list.
        at: crate::Moment,
    },
}

impl Done {
    /// A fill of a field, not yet past any read-only flag: [`crate::Viewer`] marks it so once the
    /// reader's level has let it through (ADR 4007).
    pub(crate) const fn filled(
        field: pdf_model::view::QualifiedName,
        value: pdf_model::view::Entered,
    ) -> Self {
        Self::SetField {
            field,
            value,
            past_read_only: false,
        }
    }
}

impl Done {
    /// Whether applying or unapplying this entry moves the list `Query::Attachments` answers.
    ///
    /// What `Event::AttachmentsChanged` is sent for, beside an annotation deleted that carries a
    /// file, which only the document can say (`viewer::editing::moves_the_files`). A file attached
    /// to a *page* counts, for the page's annotation carries it.
    pub(crate) fn moves_attachments(&self) -> bool {
        matches!(self, Self::Attach { .. } | Self::Detach { .. })
    }

    /// Notes on a field's value whether it was entered past a `ReadOnly` the reader's level lifted.
    pub(crate) fn lets_past(&mut self, read_only: bool) {
        if let Self::SetField { past_read_only, .. } | Self::ChooseFile { past_read_only, .. } =
            self
        {
            *past_read_only = read_only;
        }
    }

    /// The field whose value this entry types or fills, where it is one.
    pub(crate) fn typed_into(&self) -> Option<&pdf_model::view::QualifiedName> {
        match self {
            Self::SetField { field, .. } | Self::ChooseFile { field, .. } => Some(field),
            Self::CommitField { .. }
            | Self::AbandonField { .. }
            | Self::Attach { .. }
            | Self::Detach { .. }
            | Self::SetInformation { .. }
            | Self::TakeOutMetadata { .. }
            | Self::Markup { .. }
            | Self::Redact { .. }
            | Self::DiscardRedactions
            | Self::FreeText { .. }
            | Self::SetFreeText { .. }
            | Self::SetNoteText { .. }
            | Self::Note { .. }
            | Self::Reply { .. }
            | Self::State { .. }
            | Self::Delete { .. }
            | Self::Move { .. }
            | Self::Resize { .. }
            | Self::Comments { .. }
            | Self::Pages { .. }
            | Self::Import { .. }
            | Self::Acted
            | Self::TakeOut { .. } => None,
        }
    }

    /// The field whose typing this entry ends, by a commit or an abandonment.
    pub(crate) fn ends_typing(&self) -> Option<&pdf_model::view::QualifiedName> {
        match self {
            Self::CommitField { field } | Self::AbandonField { field } => Some(field),
            Self::SetField { .. }
            | Self::ChooseFile { .. }
            | Self::Attach { .. }
            | Self::Detach { .. }
            | Self::SetInformation { .. }
            | Self::TakeOutMetadata { .. }
            | Self::Markup { .. }
            | Self::Redact { .. }
            | Self::DiscardRedactions
            | Self::FreeText { .. }
            | Self::SetFreeText { .. }
            | Self::SetNoteText { .. }
            | Self::Note { .. }
            | Self::Reply { .. }
            | Self::State { .. }
            | Self::Delete { .. }
            | Self::Move { .. }
            | Self::Resize { .. }
            | Self::Comments { .. }
            | Self::Pages { .. }
            | Self::Import { .. }
            | Self::Acted
            | Self::TakeOut { .. } => None,
        }
    }
}

/// The view a document opens in: what the file states, and its marks for removal shown as marks
/// (ADR 11410).
fn view_of(document: &Document) -> ViewState {
    let mut view = ViewState::of(document);
    view.frame_the_marks(true);
    view
}

/// The two sides of the unsaved mark a host and this crate tell each other (ADR 9527); whether the
/// document *is* unsaved is [`Open::dirty`]'s, asked of the view state.
#[derive(Debug, Default)]
pub(crate) struct UnsavedMark {
    /// The work each save's bytes hold, from their making until the host says they are on disk
    /// (`Command::Written`): the mark comes off only then, because a write the host could not
    /// make leaves the reader's work unsaved (review 2470's V01, ADRs 8415 and 10546).
    pub(crate) waiting: crate::saves::Waiting,
    /// The mark as the host was last told it (`Event::Dirty`); a document opens without one.
    pub(crate) told: bool,
}

/// A whole copy's protection, held from `crate::Command::SaveFreshCopy` until it is written.
///
/// Shared rather than cloned, because [`crate::Secret`] is deliberately not [`Clone`] and a
/// [`Held`] is: one buffer of each password, cleared when the last holder drops it. Two are equal
/// only where they are the same request, which is what [`Held`]'s comparison asks (ADR 4331).
#[derive(Debug, Clone)]
pub(crate) struct HeldCopy(Arc<crate::CopyProtection>);

impl HeldCopy {
    /// The protection a command carried.
    pub(crate) fn new(protection: crate::CopyProtection) -> Self {
        Self(Arc::new(protection))
    }

    /// The protection, to write the copy under.
    pub(crate) fn protection(&self) -> &crate::CopyProtection {
        &self.0
    }
}

impl PartialEq for HeldCopy {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// An embedded file a person reached whose stream refused for want of a key the document opened
/// without, found again by the route that reached it once the key is authorized.
///
/// The name and the route rather than the file itself, because the file's stream is the keyless
/// document's — empty where its decryption failed — and the file that is handed over is the one
/// the authorized document holds under the same name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Withheld {
    /// [`pdf_model::attachment::Attachment::name`], the key the file was found under.
    pub(crate) name: String,
    /// Which act reached it, handed over unchanged with the file.
    pub(crate) asked: crate::Extraction,
    /// §O.2.1's remaining parameters, where a URI named the file.
    pub(crate) fragment: Option<String>,
    /// The annotation whose click carried it, or `None` for the document's list of files.
    pub(crate) carried_by: Option<ObjectId>,
}

/// Whether a save is the one `crate::Command::SaveRevocation` asked for (ADRs 4215, 9198).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Store {
    /// A save that writes §12.8.4.3's store only where an earlier written save marked it.
    AsMarked,
    /// The save that marks the document for the store, once its file is written.
    Fetched,
}

/// What is left to do of a widget's activation once its value is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Rest {
    /// All of it: `crate::Edit::Turn`, at a point of the page's default user space where a mouse
    /// turned the button.
    Whole(Option<(f32, f32)>),
    /// The release of a click whose press has been made, at a point of the page's default user
    /// space where the pointer was on a page.
    Release(Option<(f32, f32)>),
}

/// An operation held for `Command::Answer`, which is the *ask* level's whole state.
///
/// Resolved before it is held, both ways round, for [`Done`]'s reason: what goes ahead on a `yes`
/// is what was asked for at the moment it was asked, and a selection or a field value that moved
/// while the question stood would otherwise silently change what the person agreed to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Held {
    /// An edit, resolved.
    Edit(Done),
    /// A check box or a radio button's value, with what the widget does once it is turned: neither
    /// goes ahead without the other (ADR 10147).
    Turn {
        /// The value, resolved.
        done: Done,
        /// The widget turned.
        widget: ObjectId,
        /// What of the widget's activation is left to do.
        rest: Rest,
    },
    /// A switch of a layer Table 99's `/Locked` names, held for the reader's answer (ADR 4008).
    Layer {
        /// The optional content group.
        group: ObjectId,
        /// The state asked for.
        on: bool,
    },
    /// A print operation, with the sheet it was asked about — `crate::Command::Print`.
    ///
    /// The sheet is held for [`Self::Copy`]'s reason: under `crate::RestrictionLevel::Ask` the
    /// answer arrives after the person has read the question, and what goes ahead on a `yes` is
    /// the job they were asked about rather than whatever a dialogue says now.
    Print(crate::Sheet),
    /// §7.6.4.2's bit 12, asked of a print the reader's level for bit 3 already let through —
    /// `crate::Command::Print`.
    ///
    /// **The one held question whose `no` is an answer rather than a cancellation**, and Table
    /// 22 is why: bit 3 clear withholds printing and bit 12 clear withholds only the fidelity,
    /// with the job going ahead "limited to a low- level representation of the appearance". So a
    /// person who declines here has asked for a degraded print rather than for no print, and
    /// `Viewer::answer` begins one. ADR 1203.
    PrintFaithfully(crate::Sheet),
    /// A conversion to ISO 19005, with the target and profile it was asked about —
    /// `crate::Command::Archive`, held for [`Self::Print`]'s reason (ADR 1954).
    Archive(crate::Archiving),
    /// A media clip §13.2.2 called viable, held before it is handed over — Table 286's `/TF`
    /// asked as `pdf_model::restriction::Operation::HandOverMedia` (ADR 1961).
    Media {
        /// Table 285's `/CT`.
        content_type: Option<String>,
        /// The clip's data, decoded when the question was asked.
        media: crate::Media,
        /// A sound's own samples, as [`crate::Event::Media`] carries them.
        sound: Option<Box<crate::SoundData>>,
    },
    /// A save an XFA form's `preSave` script declined — `crate::Command::Save`, asked as
    /// `pdf_model::restriction::Operation::Save` (ADR 2763).
    ///
    /// Nothing is carried: the update is the log's, and the scripts that run before a save have
    /// run, so a `yes` writes the log as it stands and a `no` fires only the `postSave` XFA 3.3
    /// page 400's cleanup owes. `fresh_copy` is the protection of
    /// `crate::Command::SaveFreshCopy`'s whole copy where that was the save asked for (ADR 4219).
    Save {
        /// The whole copy's protection, or `None` for §7.5.6's update.
        fresh_copy: Option<HeldCopy>,
        /// Whether the save asked was `crate::Command::SaveRevocation`'s, whose mark a `yes`
        /// sets once the file is written and a `no` never sets (ADR 9198).
        store: Store,
    },
    /// A print an XFA form's `prePrint` script declined — `crate::Command::Print`, asked as
    /// `pdf_model::restriction::Operation::Print` after §7.6.4.2's bits 3 and 12 let it through
    /// (ADR 2777).
    ///
    /// The sheet and the fidelity already decided are carried, for [`Self::Print`]'s reason, and
    /// the scripts before a print have run, so a `yes` puts the document into print intent and a
    /// `no` fires only the `postPrint` XFA 3.3 page 400's cleanup owes.
    PrintCancelled {
        /// The sheet the print was asked about.
        sheet: crate::Sheet,
        /// Table 22 bit 12's answer.
        fidelity: crate::Fidelity,
    },
    /// A print every other question has let through, waiting on whether the reader may change the
    /// print scaling §12.2's `/Enforce` names — `pdf_model::restriction::Operation::
    /// OverridePreference` at the *ask* level (ADR 2840). Answered either way: a `yes` grants the
    /// print with the scaling the reader's to choose, a `no` with it held to the document's.
    PrintScaling {
        /// The sheet the print was asked about.
        sheet: crate::Sheet,
        /// Table 22 bit 12's answer.
        fidelity: crate::Fidelity,
    },
    /// The opening of a drop-down list an XFA form's `preOpen` script declined —
    /// `crate::Command::OpeningList`, asked as `pdf_model::restriction::Operation::FillInForm`
    /// (ADR 2791). The scripts before the opening have run, so a `yes` grants the list with
    /// `crate::Event::ListOpens` and a `no` fires only the `postOpen` XFA 3.3 page 400's cleanup
    /// owes.
    OpeningCancelled {
        /// §12.7.4.2's fully qualified name of the field whose list was asked for.
        field: pdf_model::view::QualifiedName,
    },
    /// A person's save of an embedded file, asked as §7.6.4.2's extract — `crate::Command::Extract`.
    ///
    /// The key the person chose rather than the bytes: the list it names is a function of a
    /// document that cannot change, so the `yes` finds the same file again.
    Extract {
        /// The key of `crate::Query::Attachments`'s row.
        name: String,
    },
    /// A press on a read-only annotation other than a widget, held at the *ask* level of
    /// `pdf_model::restriction::Operation::ChangeReadOnly` (ADR 4177). The annotation and the
    /// point are carried for [`Self::Print`]'s reason: a `yes` releases the click the person was
    /// asked about, where it was aimed.
    Press {
        /// The annotation pressed.
        annotation: ObjectId,
        /// The page the point is on.
        page: usize,
        /// The point, in the page's default user space.
        at: (f32, f32),
    },
    /// A copy, with the text already taken in both of §14.8.2.5's orders — `crate::Command::Copy`.
    Copy {
        /// §14.8.2.5's logical content order, where the structure tree reached the whole
        /// selection.
        logical: Option<String>,
        /// The same characters in page content order.
        page_order: String,
    },
    /// §12.7.6.4's form data, read and held before anything of it is applied — asked once, as
    /// `pdf_model::restriction::Operation::FillInForm` for its fields and
    /// `pdf_model::restriction::Operation::Annotate` for its annotations and every annotation of
    /// the page they replace (ADRs 8327, 8357).
    Import(Box<crate::interact::HeldImport>),
    /// The named pages of a second file, which §12.7.8's import waited for, read and held before one
    /// of them is applied. A `no` declines the references into it (ADR 10046).
    NamedPages(crate::interact::ArrivedPages),
}

impl Held {
    /// An edit that waits for its answer, with the activation of the button it turns.
    pub(crate) fn edit(done: Done, turned: Option<(ObjectId, Option<(f32, f32)>)>) -> Self {
        match turned {
            Some((widget, at)) => Self::Turn {
                done,
                widget,
                rest: Rest::Whole(at),
            },
            None => Self::Edit(done),
        }
    }
}

impl Held {
    /// What is being asked about, in the words of [`crate::viewer`]'s refusal of a second
    /// question while this one waits (ADR 8416).
    pub(crate) const fn about(&self) -> &'static str {
        match self {
            Self::Edit(_) | Self::Turn { .. } => "an edit",
            Self::Layer { .. } => "switching a locked layer",
            Self::Print(_)
            | Self::PrintFaithfully(_)
            | Self::PrintCancelled { .. }
            | Self::PrintScaling { .. } => "printing",
            Self::Archive(_) => "an archival copy",
            Self::Media { .. } => "handing media over",
            Self::Save {
                fresh_copy: None, ..
            } => "saving",
            Self::Save {
                fresh_copy: Some(_),
                ..
            } => "saving a whole copy",
            Self::OpeningCancelled { .. } => "a field's opening",
            Self::Extract { .. } => "saving an embedded file",
            Self::Press { .. } => crate::questions::A_READ_ONLY_PRESS,
            Self::Copy { .. } => "copying text",
            Self::Import(_) => "importing form data",
            Self::NamedPages(_) => "the pages an import takes from another file",
        }
    }
}

/// A page, interpreted.
#[derive(Debug)]
/// Which page it is of is [`OnScreen::page`], which is what holds it.
pub(crate) struct Interpreted {
    /// Its drawing commands, resolution-independent and shared with whatever is drawing them.
    pub(crate) list: Arc<DisplayList>,
    /// What could not be drawn, already worded.
    pub(crate) reports: Vec<String>,
    /// What could not be *read*: the per-code counts `Query::Readback` answers with.
    ///
    /// Kept rather than recomputed for the reason `placed` is kept — it is only knowable while
    /// the page is being interpreted — and it costs three words per page rather than a vector.
    pub(crate) shortfall: pdf_model::content::Shortfall,
    /// The images and forms this page drew with their own `/Measure`, and where each landed.
    ///
    /// Kept for `placed`'s reason — the CTM at an object's `Do` is only knowable while the page
    /// is interpreted — so that a measurement finds an object's own scale and registration beside
    /// the page's `/VP` (ADR 3030). Empty on nearly every page.
    pub(crate) measured_xobjects: Vec<pdf_model::measurement::MeasuredXObject>,
    /// What the page reads back, as this reading made it: final unless [`Self::deferred`].
    readback: Readback,
    /// Whether this reading left §14.9's structure-element statements unread, which makes
    /// [`Self::readback`] provisional — `pdf_model::content::Interpretation::structure_deferred`.
    ///
    /// A page's first read draws first and reads the structure after: §14.9.4's `/ActualText` and
    /// §14.9.2–§14.9.5's descriptions change what the page is copied, searched and spoken as and
    /// no mark on it, and reaching them is a walk up `/P` to the structure root (ADR 3285).
    deferred: bool,
    /// The readback taken from a reading that asked the structure, the first time anything asks
    /// a [`Self::deferred`] page for its readback ([`OnScreen::readback`]).
    settled: OnceLock<Readback>,
    /// What on this page looks like a signature by its words, looked for when the marks beside the page
    /// are first asked for ([`crate::Viewer::signature_marks`]).
    looks_signed: OnceLock<Vec<crate::signature_marks::Drawn>>,
    /// Whether this page has an annotation §12.5.3's `NoZoom` makes depend on the magnification.
    ///
    /// The whole point of `NeedsRender` carrying a display list is that a zoom re-rasterises
    /// without re-interpreting, and `NoZoom` is the one thing in the standard that breaks it.
    /// This is what keeps the breakage where the clause put it: 51 of the 974 corpus documents
    /// carry such an annotation and the other 923 never re-interpret on a zoom.
    pub(crate) view_dependent: bool,
    /// The conditions a draw of this reading has declined and the page has been told of, each
    /// once (`Command::Declined`, ADR 2290). Empty on nearly every page.
    pub(crate) declined: Vec<String>,
    /// What this reading's type 4 functions meet where a draw evaluates them, asked after each
    /// draw: §8.7.4.5.2's type 1 grid is evaluated by whatever draws [`Self::list`], after the
    /// interpretation's own reports were written, and §7.10.5.3 makes what it meets there an
    /// error to say (ADRs 2848, 2946).
    pub(crate) after_drawing: pdf_model::content::AfterDrawing,
    /// How many of [`Self::reports`] are the page's own, before the document's sentences said
    /// once (`crate::notes::losses`, `crate::notes::repairs`, `crate::notes::cuts`): what a page
    /// kept off the screen says
    /// again when it comes back, as a page read again would (ADR 4228).
    pub(crate) own_reports: usize,
    /// How many of [`Self::reports`] say how a departure of the file's was read past, with nothing
    /// left out of the picture for it: what [`crate::Viewer::undrawn`] leaves out of its count
    /// (ADR 11118).
    pub(crate) repairs: usize,
    /// What the interpretation charged its list and readback (`Interpretation::list_bytes`): what
    /// keeping the page off the screen costs against [`kept::Kept`]'s budget.
    pub(crate) bytes: usize,
    /// What the distinct rasters its list draws hold (`Interpretation::resident`), which
    /// [`kept::Kept`] charges a page left earlier for (ADR 10138).
    pub(crate) rasters: usize,
}

/// What one page reads back: its text and everything that is an offset into it, which a
/// selection, a search, a copy and the accessibility tree read (ISO 32000-2 §14.7–§14.9).
#[derive(Debug)]
pub(crate) struct Readback {
    /// The page's text, in the order the content stream showed it.
    pub(crate) text: String,
    /// Where each of that text's character codes sits on the page.
    ///
    /// Kept rather than rebuilt because a selection is dragged: a pointer move asks this
    /// question sixty times a second, and re-interpreting the page to answer it would be
    /// 2 000 M instructions a frame.
    pub(crate) placed: Vec<Placed>,
    /// §14.7.5.2's marked-content spans over that readback, for §14.9's tree.
    ///
    /// Kept for the same reason `placed` is and at a far smaller cost: a page's structure tree
    /// is asked for when a screen reader attaches and again on every page change, and the map
    /// from a `/MCID` to the text it produced is only knowable during interpretation. Empty for
    /// the 885 of 974 corpus documents that tag nothing.
    pub(crate) marked: Vec<pdf_model::content::MarkedSpan>,
    /// §14.8.2.2's artifact spans over that readback, which a copy in logical order leaves out
    /// (ADR 1948). Empty on every page that marks none, which is nearly all of them.
    pub(crate) artifacts: Vec<pdf_model::content::ArtifactSpan>,
    /// §14.7.5.3's annotations and `XObject`s the structure tree claims, with what each read back,
    /// which a copy in logical order places where the tree names them (ADR 1970) and §14.9's tree
    /// attributes to the element naming them. Empty on every untagged page.
    pub(crate) objects: Vec<pdf_model::content::ObjectSpan>,
    /// The objects §8.11 hid every time the page met them (`Interpretation::hidden_objects`),
    /// which §14.9's tree reads to leave out what nothing of is shown (ADR 7213).
    pub(crate) hidden_objects: std::collections::BTreeSet<ObjectId>,
    /// The identifiers each of those forms carries (`Interpretation::hidden_identifiers`), for an
    /// element whose `/K` states no `/Stm` (ADR 7286).
    pub(crate) hidden_identifiers: BTreeMap<ObjectId, std::collections::BTreeSet<i64>>,
    /// §14.9's `/Alt`, `/E` and `/Lang` spans, kept beside them for the same reason.
    pub(crate) described: Vec<pdf_model::accessibility::Described>,
    /// The catalog's `/Lang`, which §14.9.2.3 makes the document-wide default.
    pub(crate) language: Option<String>,
}

impl Readback {
    /// The readback half of an interpretation, taken out of it.
    pub(crate) fn taken_from(interpretation: &mut Interpretation) -> Self {
        Self {
            text: std::mem::take(&mut interpretation.text),
            placed: std::mem::take(&mut interpretation.text_layer),
            marked: std::mem::take(&mut interpretation.marked),
            artifacts: std::mem::take(&mut interpretation.artifacts),
            objects: std::mem::take(&mut interpretation.objects),
            hidden_objects: std::mem::take(&mut interpretation.hidden_objects),
            hidden_identifiers: std::mem::take(&mut interpretation.hidden_identifiers),
            described: std::mem::take(&mut interpretation.described),
            language: interpretation.language.take(),
        }
    }
}

impl Interpreted {
    /// A page's reading, kept: `readback` is final unless `deferred` says the reading left the
    /// structure unread.
    pub(crate) fn new(reports: Vec<String>, mut interpretation: Interpretation) -> Self {
        let reports_len = reports.len();
        let shortfall = interpretation.shortfall();
        let after_drawing = interpretation.after_drawing();
        let deferred = interpretation.structure_deferred;
        let readback = Readback::taken_from(&mut interpretation);
        Self {
            shortfall,
            after_drawing,
            reports,
            measured_xobjects: interpretation.measured_xobjects,
            readback,
            deferred,
            settled: OnceLock::new(),
            looks_signed: OnceLock::new(),
            view_dependent: interpretation.view_dependent,
            declined: Vec::new(),
            own_reports: reports_len,
            repairs: interpretation.repaired.len(),
            bytes: interpretation.list_bytes,
            rasters: interpretation.resident.rasters,
            list: Arc::new(interpretation.display_list),
        }
    }
}

/// What a page shown as an older state of the document had it was read under ([`OnScreen::behind`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Behind {
    /// [`Open::ink`] when the read was handed out.
    pub(crate) ink: u64,
    /// Whether the page shows a mark §12.5.3's `NoZoom` keeps at one size on the screen. Drawn from
    /// this reading at another magnification it would stand at a size it never has.
    pub(crate) fixed: bool,
    /// Whether it was read for a first look, a picture of it coarser than it is drawn at
    /// ([`pdf_model::content::first_look`], ADR 10665). No command reads such a page in place: the
    /// host said that it hands the read out ([`crate::Viewer::takes_a_first_look`]).
    pub(crate) coarse: bool,
}

impl OnScreen {
    /// Leaves the page to a first read of its own, what it was read as let go; the last picture a host
    /// has of it stands until then.
    pub(crate) fn is_read_again(&mut self) {
        self.interpreted = None;
        self.behind = None;
        self.revision = 0;
    }

    /// What on this page looks like a signature by its words, where the page has been interpreted.
    pub(crate) fn drawn_signatures(&self) -> Option<&[crate::signature_marks::Drawn]> {
        let interpreted = self.interpreted.as_ref()?;
        // The words as shown, whatever §14.9.4 has them read as: this asks what a person sees, and the
        // reading that asks the structure is not made for it.
        let readback = &interpreted.readback;
        Some(
            interpreted
                .looks_signed
                .get_or_init(|| crate::signature_marks::drawn(&readback.text, &readback.placed)),
        )
    }

    /// This page's readback, where it has been interpreted: the reading's own, or — where that
    /// reading left §14.9's structure unread — the page read again with the structure asked, once.
    ///
    /// The second reading reads what the first would have: every change to the view that this page
    /// reads discards the interpretation ([`Open::stale`]), but for the magnification, on which the
    /// readback of a page whose marks do not depend on it does not either. It keeps no
    /// replacement and no list; only its readback is wanted (ADR 3285).
    ///
    /// `None` too for a page that is [`Self::behind`] where that second reading would be needed: the
    /// document has moved on, so it would be of another state than the marks shown, and it would
    /// stop the thread that answers for the length of the read that is already out for the page as it
    /// stands (ADR 10181).
    pub(crate) fn readback<'a>(&'a self, open: &Open) -> Option<&'a Readback> {
        let interpreted = self.interpreted.as_ref()?;
        if !interpreted.deferred {
            return Some(&interpreted.readback);
        }
        if self.behind.is_some() {
            return None;
        }
        Some(interpreted.settled.get_or_init(|| {
            let mut whole = pdf_model::content::interpret_importing(
                &open.document,
                &self.object,
                &open.view,
                &open.fonts,
                &open.references,
            );
            Readback::taken_from(&mut whole)
        }))
    }
}

/// A render the host has not answered yet.
#[derive(Debug)]
pub(crate) struct Pending {
    /// What the answer must carry to be believed.
    pub(crate) token: RenderToken,
    /// Which page it is of.
    pub(crate) page: usize,
    /// What it is being drawn into.
    pub(crate) target: TargetSpec,
    /// Which interpretation of that page it is of.
    pub(crate) revision: u64,
}

impl Open {
    /// What the pages kept off the screen may be charged: the host's memo budget less what the
    /// memo of rasters and profiles already holds, so that the two together keep to the one
    /// figure a host states (review 2470's V11, ADR 9201). The memo comes first because what it
    /// holds serves every page after, and a kept page serves one turn.
    pub(crate) fn kept_budget(&self) -> usize {
        let held = self.fonts.memo_report().map_or(0, |report| report.bytes);
        self.fonts.memo_budget().saturating_sub(held)
    }

    /// Opens a document and reads the three things every page turn would otherwise re-read.
    ///
    /// `limits` are [`pdf_syntax::Limits::DEFAULT`] for a document a host named, and the source's
    /// for one a §12.6.4.3 or §12.6.4.7 action reached and a person then unlocked, which is held
    /// to the bounds of the document the action was in, as the jump made without a prompt is.
    ///
    /// # Errors
    ///
    /// Whatever `pdf_syntax` says about the file, including §7.6.4.1's
    /// [`pdf_syntax::SyntaxError::PasswordRequired`], which the caller turns into a prompt
    /// rather than into a failure.
    pub(crate) fn new(
        bytes: impl Into<pdf_syntax::FileBytes>,
        password: Option<&crate::Secret>,
        recipient: Option<&crate::RecipientSecret>,
        limits: pdf_syntax::Limits,
    ) -> Result<Self, pdf_syntax::SyntaxError> {
        Ok(Self::around(Self::read(
            bytes, password, recipient, limits,
        )?))
    }

    /// Reads a file under a password or §7.6.5.1's recipient key, without deriving anything a page
    /// turn needs.
    ///
    /// Apart from [`Self::new`] for §12.7.8's named page, whose file is read after §7.6.4.1's
    /// prompt and drawn into another document rather than shown (ADR 1335).
    ///
    /// # Errors
    ///
    /// [`Self::new`]'s.
    pub(crate) fn read(
        bytes: impl Into<pdf_syntax::FileBytes>,
        password: Option<&crate::Secret>,
        recipient: Option<&crate::RecipientSecret>,
        limits: pdf_syntax::Limits,
    ) -> Result<Document, pdf_syntax::SyntaxError> {
        let bytes = bytes.into();
        let read = Document::open_with_password(
            bytes.clone(),
            limits,
            // The one call in this crate that reads a password, which is what
            // `Secret::reveal` is named to make visible at its call site. §7.6.4.1's default
            // user password is the empty string, so a document opened without one asks with it.
            password.map_or("", crate::Secret::reveal),
        );
        // §7.6.5.1's match, tried only once the file has said that its handler is a public-key
        // one and that no key was offered: a document that is not encrypted to recipients never
        // reads the key, and costs nothing for one being held (ADR 2822). The second read
        // re-reads the cross-reference table, which a public-key document pays once.
        match (read, recipient) {
            (Err(pdf_syntax::SyntaxError::RecipientRequired), Some(recipient)) => {
                let key = pdf_syntax::RecipientKey::new(
                    recipient.certificate().to_vec(),
                    recipient.reveal_key(),
                )?;
                Document::open_with_recipient(bytes, limits, &key)
            }
            (read, _) => read,
        }
    }

    /// Everything the viewer derives from a document, read once.
    ///
    /// Separate from [`Self::new`] because §12.6.4.4's embedded go-to produces a `Document` that
    /// was never a file: it comes out of §7.11.4's embedded file stream inside the document
    /// already open, and everything below it is the same.
    pub(crate) fn around(document: Document) -> Self {
        Self::around_shared(Arc::new(document))
    }

    /// [`Self::around`], for a document already shared — a parent §12.6.4.4's walk returned to.
    #[expect(
        clippy::too_many_lines,
        reason = "one line for each field, which read as the table they are"
    )]
    pub(crate) fn around_shared(document: Arc<Document>) -> Self {
        let allowance = crate::viewer::allowance::Allowance::of(&document);
        let pages = Pages::new(&document);
        let page_count = pages.len();
        let (page_index, open_view) = opened_at(&document, &pages);
        drop(pages);
        // Read here, unlike the outline, because the opening announcement names the opening page
        // by its §12.4.2 label — the caption beside it needs it — and by one descent of the
        // number tree, so a file stating a range a page is not read whole for it (ADR 9351).
        let opening_label = (page_index, PageLabels::label_of_one(&document, page_index));
        // Table 29: the layout "shall be used when the document is opened". One name off the
        // catalog dictionary, which is already resolved — no page is read for it and no tree is
        // walked, so it costs nothing on the launch path.
        let stated_layout = pdf_model::viewer_preferences::Opening::stated_layout(&document);
        Self {
            opened: Arc::clone(&document),
            view: view_of(&document),
            document,
            stood: None,
            labels: OnceLock::new(),
            opening_label,
            outline: OnceLock::new(),
            page_indices: OnceLock::new(),
            sections: OnceLock::new(),
            articles: OnceLock::new(),
            page_count,
            page_index,
            layout: stated_layout.unwrap_or_default(), // not a repair: Table 29's own default.
            stated_layout,
            zoom: INITIAL_ZOOM,
            presented: false,
            report: Report::Owed,
            in_hand: BTreeMap::new(),
            consent: crate::scripting::Consent::default(),
            scripts_said: 0,
            pending_views: open_view.into_iter().collect(),
            retained_corner: None,
            retained_magnification: None,
            visible: Vec::new(),
            allowance,
            posters_raised: std::collections::BTreeSet::new(),
            history: crate::history::History::default(),
            scroll: (0.0, 0.0),
            travel: None,
            pointed: None,
            on_screen: Vec::new(),
            files_of: None,
            in_order: None,
            rearranged: None,
            layers_at: None,
            shown_for: 0.0,
            node: None,
            node_shown_for: 0.0,
            form_clocks: BTreeMap::new(),
            saved_groups: None,
            revision: 0,
            ink: 0,
            read_under: None,
            view_superseded: 0,
            turned: crate::ViewTurn::None,
            pointer: None,
            pressed: None,
            pressed_on: None,
            inside: None,
            hovered: None,
            focus: None,
            marks_in_file: BTreeMap::new(),
            awaited: crate::awaited::Awaited::default(),
            submitted: crate::submitted::Submitted::default(),
            fragment_import: None,
            parents: Vec::new(),
            reached: Reached::ByAPerson,
            asking: None,
            certification: Certification::Stands,
            authorizing: Vec::new(),
            signed_view: None,
            ends: OnceLock::new(),
            printing: None,
            restrictions: crate::RestrictionOverride::NONE,
            log: Vec::new(),
            cursor: 0,
            beside: edits::Beside::default(),
            refused_turn: None,
            value_given: None,
            turned_by_the_press: None,
            mark: UnsavedMark::default(),
            selection: None,
            pending_selection: None,
            selects_all_of: None,
            searching: None,
            opening_file: None,
            highlights: Vec::new(),
            readbacks: crate::readback::Readbacks::default(),
            fonts: Arc::new(pdf_model::FontCache::new()),
            references: Arc::new(pdf_model::reference::Supply::none()),
            losses_said: 0,
            scan_refusal_said: false,
            repairs_said: std::collections::BTreeSet::new(),
            cuts_said: std::collections::BTreeSet::new(),
            about: OnceLock::new(),
            signatures: crate::signature_marks::Found::default(),
            foreseen: OnceLock::new(),
            earlier: Arc::default(),
            judged: 0,
            reporting: Arc::new(()),
            every_file: None,
            policy_copies: Vec::new(),
            revocation_fetched: Vec::new(),
            revocation_stored: false,
            kept: kept::Kept::default(),
            not_ahead: Vec::new(),
        }
    }
}

/// The page a document opens on, and the view of it its catalog states, if any.
///
/// §12.3.2.1: "the optional `OpenAction` entry in a document's catalog dictionary may specify a
/// destination that shall be displayed when the document is opened." Table 29 states the other
/// half — an absent or unresolvable entry means the top of the first page — which is why nothing
/// is reported here.
fn opened_at(
    document: &Document,
    pages: &Pages<'_>,
) -> (usize, Option<pdf_model::destination::View>) {
    pdf_model::destination::Destination::open_action(document)
        .and_then(|destination| {
            let index = destination.page_index(document, pages)?;
            (index < pages.len()).then_some((index, Some(destination.view)))
        })
        .unwrap_or((0, None))
}

/// What one page of an arrangement is interpreted into, with its reports already worded.
pub(crate) struct Read {
    /// The interpretation itself.
    pub(crate) interpretation: Interpretation,
    /// What it could not draw, as sentences.
    pub(crate) reports: Vec<String>,
    /// The page object, so that the caller need not walk the page tree for it again.
    pub(crate) object: Page,
    /// What §12.5.3's annotations can be re-placed from, where this read made one.
    ///
    /// **`None` means "nothing new", not "throw the old one away"**: a read that *used* a
    /// replacement did not make a second one, and the one it used is still good — so the caller
    /// installs a `Some` and leaves a `None` alone. [`Open::stale`] is what discards them.
    pub(crate) replaceable: Option<Replaceable>,
    /// Whether a picture of it is still coarse, so that the page has to be read once more
    /// ([`Behind::coarse`]).
    pub(crate) coarse: bool,
}

/// How a page nobody has seen is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// With its slow pictures coarse, for a screen that shows it while the page is read whole
    /// ([`pdf_model::content::first_look`]).
    First,
    /// As it is.
    Whole,
}

/// A page's [`pdf_model::content::Replacement`], and whether the reading that made it left
/// §14.9's structure unread.
///
/// **A page is first read for its marks, and its replacement is made by that reading** (ADR
/// 3285): §14.9's structure statements change what the page reads back and no mark on it, so on a
/// tagged document the content half a replacement keeps carries a provisional readback. That is
/// no reason to throw it away — a re-placement under the same deferring view says it is
/// provisional exactly as the first reading did, and [`OnScreen::readback`] asks the structure
/// when something reads it — but it is a reason a *whole* reading may not be made from it, which
/// is what this flag is for. Dropping it instead made every wheel notch over a tagged page with a
/// `NoZoom` annotation a whole interpretation of the page (ADR 5205).
#[derive(Debug, Clone)]
pub(crate) struct Replaceable {
    /// What `pdf_model::content::replace` re-places §12.5.3's annotations from.
    pub(crate) replacement: Arc<pdf_model::content::Replacement>,
    /// Whether the reading that made it left §14.9's structure unread
    /// (`Interpretation::structure_deferred`): only a reading made for its marks may use it then.
    pub(crate) deferred: bool,
}

impl Replaceable {
    /// The replacement an interpretation kept, with what that interpretation left unread.
    fn kept(
        interpretation: &Interpretation,
        replacement: Option<pdf_model::content::Replacement>,
    ) -> Option<Self> {
        replacement.map(|replacement| Self {
            replacement: Arc::new(replacement),
            deferred: interpretation.structure_deferred,
        })
    }
}

/// A page's first read, from the parts of [`Open`] it needs and no others — for a read run on a
/// thread of its own while the document's state is consulted on another (ADR 1855). The same
/// read [`interpret`] makes of a page that holds no replacement yet, which page one at launch
/// never does.
pub(crate) fn first_read(
    document: &Arc<Document>,
    page: Page,
    view: &ViewState,
    fonts: &pdf_model::FontCache,
    references: &pdf_model::reference::Supply,
    look: Look,
) -> Read {
    // A first read is wanted for its marks, so §14.9's statements a structure element makes
    // over its content — what the page reads back as, never what it draws — are left for
    // `OnScreen::readback` to ask (ADR 3285, `CLAUDE.md`'s "Nothing eager").
    let mut drawing = view.clone();
    drawing.set_structure_deferred(true);
    let whole =
        || pdf_model::content::interpret_replaceable(document, &page, &drawing, fonts, references);
    let (interpretation, replaceable, coarse) = match look {
        Look::Whole => {
            let (interpretation, replaceable) = whole();
            (interpretation, replaceable, false)
        }
        Look::First => {
            use pdf_model::content::first_look::{FirstLook, read};
            match read(document, &page, &drawing, fonts, references) {
                FirstLook::Whole(read) => (read.0, read.1, false),
                FirstLook::Coarse(coarse) => (coarse.until_the_page_is_read(), None, true),
            }
        }
    };
    let replaceable = Replaceable::kept(&interpretation, replaceable);
    let reports = interpretation
        .unsupported
        .iter()
        .map(crate::report::describe)
        .chain(
            interpretation
                .repaired
                .iter()
                .map(|class| crate::report::describe_repair(class)),
        )
        .collect();
    Read {
        interpretation,
        reports,
        object: page,
        replaceable,
        coarse,
    }
}

/// The interpretation of a page, with its reports already worded.
///
/// **`replace` where there is something to replace from, and a whole interpretation otherwise**,
/// and the two produce the same [`Interpretation`] — which is a property rather than a hope:
/// `pdf_model::content::replace` restores the interpreter's state at the seam before §12.5.3's
/// annotation pass and runs that pass again, and `pdf-model`'s
/// `a_replaced_page_is_the_page_it_would_have_been_interpreted_as` compares the two field by field
/// over every corpus page the clause is about. ADR 0777.
pub(crate) fn interpret(open: &Open, index: usize) -> Option<Read> {
    read(open, index, &open.view, Turned::AsTheView)
}

/// [`interpret`] for a page that goes to a printer: as the file has it, however the view is turned
/// ([`Open::page_to_print`]).
pub(crate) fn interpret_to_print(open: &Open, index: usize) -> Option<Read> {
    read(open, index, &open.view, Turned::AsTheFile)
}

/// [`interpret`] for a page wanted on the screen: where it has nothing to replace from, it is
/// read as [`first_read`] reads, its marks first and §14.9's structure when its readback is asked
/// ([`OnScreen::readback`], ADR 3285).
pub(crate) fn interpret_to_draw(open: &Open, index: usize) -> Option<Read> {
    let mut drawing = open.view.clone();
    drawing.set_structure_deferred(true);
    read(open, index, &drawing, Turned::AsTheView)
}

/// Which way up [`read`] reads a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turned {
    /// As the view is turned.
    AsTheView,
    /// As the file states it.
    AsTheFile,
}

/// [`interpret`]'s body, under `view`: `open.view`, or a copy of it differing in
/// [`ViewState::structure_deferred`] alone.
///
/// **A replacement is used under the view it was made under**, which is `replace`'s
/// precondition: every replacement a page holds was made by a reading for its marks, so a reading
/// for its marks re-places from any of them, and a whole reading only from one whose reading
/// deferred nothing — the rest would hand a search or a print the provisional readback
/// [`Replaceable`] describes.
///
/// **A re-placement takes the page object the screen already holds** rather than walking §7.7.3's
/// page tree for it again: a replacement outlives nothing [`Open::stale`] discards, so the object
/// beside it was read under the same view. On ISO 32000-2's own file the walk was three quarters
/// of what a wheel notch over a `NoZoom` page cost once the notch re-placed (ADR 5205).
///
/// Nor is a replacement of a turned page used for one read as the file has it: its content half was
/// placed the way the view is turned.
fn read(open: &Open, index: usize, view: &ViewState, turned: Turned) -> Option<Read> {
    let same_way = turned == Turned::AsTheView || open.turned == crate::ViewTurn::None;
    let replacing = open.on(index).filter(|_| same_way).and_then(|on_screen| {
        on_screen
            .replaceable
            .as_ref()
            .filter(|kept| view.structure_deferred() || !kept.deferred)
            .map(|kept| (on_screen.object.clone(), kept))
    });
    let (page, interpretation, replaceable) = if let Some((page, kept)) = replacing {
        let interpretation = pdf_model::content::replace(
            &open.document,
            &page,
            view,
            &open.fonts,
            &open.references,
            &kept.replacement,
        );
        (page, interpretation, None)
    } else {
        let page = match turned {
            Turned::AsTheView => open.page(index)?,
            Turned::AsTheFile => open.page_to_print(index)?,
        };
        let reading = if open.on(index).is_some_and(|on_screen| on_screen.worked_in) {
            pdf_model::content::interpret_keeping_content
        } else {
            pdf_model::content::interpret_replaceable
        };
        let (interpretation, replacement) =
            reading(&open.document, &page, view, &open.fonts, &open.references);
        let replaceable = Replaceable::kept(&interpretation, replacement);
        (page, interpretation, replaceable)
    };
    let reports = interpretation
        .unsupported
        .iter()
        .map(crate::report::describe)
        .chain(
            interpretation
                .repaired
                .iter()
                .map(|class| crate::report::describe_repair(class)),
        )
        .collect();
    Some(Read {
        interpretation,
        reports,
        object: page,
        replaceable,
        coarse: false,
    })
}

/// What a document reads after page one, packaged for a thread the host chooses.
///
/// **`CLAUDE.md` principle 2 defers it and `viewer-core`'s rule 4 forbids the core a thread of
/// its own, and this is how both are kept.** §12.3.3's outline and §7.7.3's whole page tree,
/// placed, are what the title bar's section needs and what page one does not: 100.6 M of the
/// 185.1 M instructions a 1023-page open executed before they left it. A host takes this from
/// [`crate::Viewer::preparation`] once page one is on its way, calls [`Self::run`] on any thread —
/// a handle to the immutable file is all it holds — and hands what comes back to
/// [`crate::Viewer::prepared`]. A host that never asks loses nothing but the timing: the first
/// use reads both, on the thread that asked (ADR 1543).
///
/// **Or the report of a signed document**, or of one that may have been, where a person waits for it:
/// §12.8's digests read every signed octet and so cost what the file is long, which the outline is
/// not made to wait for (ADRs 10232, 10466). **Or every file the document carries**, where a person
/// opened the list of them (ADR 11687). What a report is judged under crosses with it: the reader's trust policy and what a host
/// fetched, as they stood when this was taken.
#[derive(Debug)]
pub struct Preparation {
    /// The document this was taken for, so that an answer names its document (trap 104).
    pub(crate) id: crate::DocumentId,
    /// The file, shared with the [`Open`] it came from.
    pub(crate) document: Arc<Document>,
    /// What the report is made from, where this makes a report and reads nothing else.
    pub(crate) judging: Option<Judging>,
    /// Whether this looks for every file the document carries and reads nothing else.
    pub(crate) files: bool,
    /// Raised by a host that no longer wants the answer ([`Self::stopper`]).
    pub(crate) stop: PreparationStop,
}

/// What a document's report is made from, taken as it stood when a [`Preparation`] was.
#[derive(Debug)]
pub(crate) struct Judging {
    /// [`Open::opened`].
    pub(crate) opened: Arc<Document>,
    /// [`Open::earlier`].
    pub(crate) earlier: Arc<OnceLock<pdf_signature::signature::EarlierSignatures>>,
    /// Whom the reader believes.
    pub(crate) trust: Arc<crate::TrustPolicy>,
    /// [`Open::policy_copies`].
    pub(crate) copies: Vec<crate::notes::FetchedCopy>,
    /// [`Open::revocation_fetched`].
    pub(crate) fetched: Vec<crate::notes::FetchedRevocation>,
    /// [`Open::judged`].
    pub(crate) judged: u64,
    /// Held until the answer is handed back or lost, which is how the document knows that one is
    /// coming ([`Open::reporting`]).
    pub(crate) coming: Arc<()>,
}

impl Judging {
    /// The report.
    fn report(self) -> Reported {
        Reported {
            about: crate::notes::about(
                &self.opened,
                &self.earlier,
                &self.trust,
                &self.copies,
                &self.fetched,
            ),
            judged: self.judged,
            _coming: self.coming,
        }
    }
}

/// A report a [`Preparation`] made.
#[derive(Debug)]
pub(crate) struct Reported {
    /// What the document says about itself.
    pub(crate) about: crate::notes::About,
    /// The [`Open::judged`] it was made under.
    pub(crate) judged: u64,
    /// As [`Judging::coming`].
    pub(crate) _coming: Arc<()>,
}

impl Preparation {
    /// Reads the outline, places the page tree and reads the labelling ranges. The whole of the
    /// work, and none of it the core's state: it touches only the file, so it may run beside anything the core does.
    ///
    /// **A raised [`PreparationStop`] ends it at the next of its parts** (review 2317 finding C08,
    /// ADR 6805). The work is four parts — §12.3.3's outline read, §7.7.3's page tree placed, the
    /// outline's items grouped by page, §12.4.2's labelling ranges read (ADR 9351) — and the flag is looked at before each, so after it is
    /// raised the part under way ends and none after it begins. That part is bounded by the budget
    /// `pdf-model` already holds it to: 2¹⁶ outline items, 2²⁰ page-tree nodes visited, 2²⁰
    /// number-tree pairs. What was
    /// read before the stop is still handed back, and [`crate::Viewer::prepared`] keeps it; the
    /// rest is read where it is first used, as for a host that never prepared.
    ///
    /// A report is one part, begun or not: its bound is the length of the file for each signature it
    /// checks. The search for files looks at the flag before each page.
    #[must_use]
    pub fn run(self) -> Prepared {
        self.read_parts(|| {})
    }

    /// Whether this makes a signed document's report and reads nothing of its outline.
    #[must_use]
    pub const fn makes_a_report(&self) -> bool {
        self.judging.is_some()
    }

    /// Whether the outline is among what this reads, which a window's contents wait for.
    #[must_use]
    pub const fn reads_the_outline(&self) -> bool {
        self.judging.is_none() && !self.files
    }

    /// A handle that stops this preparation from another thread: the host's, once it has dropped
    /// the answer this would hand it.
    #[must_use]
    pub fn stopper(&self) -> PreparationStop {
        self.stop.clone()
    }

    /// [`Self::run`], calling `after_each` once each of the first three parts has ended — where a
    /// test raises the flag at a boundary of its choosing.
    fn read_parts(self, mut after_each: impl FnMut()) -> Prepared {
        if let Some(judging) = self.judging {
            return Prepared {
                id: self.id,
                document: self.document,
                outline: None,
                indices: None,
                sections: None,
                labels: None,
                report: self.stop.wanted().then(|| judging.report()),
                every_file: None,
            };
        }
        if self.files {
            let found = pdf_model::attachment::everywhere::while_wanted(&self.document, &|| {
                self.stop.wanted()
            });
            return Prepared {
                id: self.id,
                document: self.document,
                outline: None,
                indices: None,
                sections: None,
                labels: None,
                report: None,
                every_file: found,
            };
        }
        let pages = Pages::new(&self.document);
        let outline = self
            .stop
            .wanted()
            .then(|| Outline::read(&self.document, &pages));
        after_each();
        let indices = self.stop.wanted().then(|| pages.indices());
        after_each();
        drop(pages);
        let sections = match (&outline, &indices) {
            (Some(outline), Some(indices)) if self.stop.wanted() => {
                Some(outline.sections(&self.document, indices))
            }
            _ => None,
        };
        after_each();
        let labels = self.stop.wanted().then(|| PageLabels::read(&self.document));
        Prepared {
            id: self.id,
            document: self.document,
            outline,
            indices,
            sections,
            labels,
            report: None,
            every_file: None,
        }
    }
}

/// Tells a running [`Preparation`] that its answer is no longer wanted, so that it stops at the
/// next of its parts rather than read to its end ([`Preparation::run`]).
///
/// A thread cannot be stopped from outside; this is the flag the work looks at instead. A host
/// raises it where it drops the answer — a confined worker whose next document has opened, a
/// window whose document is closed or replaced, or a window that closes — and a preparation
/// nobody stops runs to its end, as it always did.
#[derive(Debug, Clone, Default)]
pub struct PreparationStop(Arc<AtomicBool>);

impl PreparationStop {
    /// Raises the flag; the preparation sees it before its next part.
    pub fn stop(&self) {
        // `Relaxed`: the flag publishes nothing but itself, and a part begun a moment late is
        // within the bound `Preparation::run` states.
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether the flag has been raised: what a host's test reads to see that it stopped what it
    /// no longer wanted.
    #[must_use]
    pub fn raised(&self) -> bool {
        !self.wanted()
    }

    /// Whether the answer is still wanted.
    fn wanted(&self) -> bool {
        !self.0.load(Ordering::Relaxed)
    }
}

/// What [`Preparation::run`] read, waiting to be handed to [`crate::Viewer::prepared`].
#[derive(Debug)]
pub struct Prepared {
    /// The document it was read for.
    pub(crate) id: crate::DocumentId,
    /// The file it was read from: an answer for a document since closed, or for another file
    /// opened under the same id, is told apart by this rather than by the id alone.
    pub(crate) document: Arc<Document>,
    /// §12.3.3's outline, unless the preparation was stopped first.
    pub(crate) outline: Option<Outline>,
    /// §7.7.3's page tree, placed, unless the preparation was stopped first.
    pub(crate) indices: Option<BTreeMap<ObjectId, usize>>,
    /// The outline's items by page (ADR 4460), unless the preparation was stopped first.
    pub(crate) sections: Option<Sections>,
    /// §12.4.2's labelling ranges, read whole (ADR 9351), unless the preparation was stopped first.
    pub(crate) labels: Option<PageLabels>,
    /// The report, where the document is signed and the preparation was not stopped first.
    pub(crate) report: Option<Reported>,
    /// Every file the document carries, where that was asked and not stopped.
    pub(crate) every_file: Option<pdf_model::attachment::everywhere::Everywhere>,
}

#[cfg(test)]
mod tests {
    use super::magnification::content_box;

    /// One page placing form 5, and forms 5 onwards `levels` of them, each but the last placing
    /// the next twice and the last selecting a colour space — a fan-out ADR 4075 does not decide once.
    fn fan_out(levels: usize) -> Vec<u8> {
        use std::fmt::Write as _;

        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /XObject << /F 5 0 R >> >> /Contents 4 0 R >>"
                .to_owned(),
            "<< /Length 5 >>\nstream\n/F Do\nendstream".to_owned(),
        ];
        for level in 0..levels {
            let (resources, content) = if level.saturating_add(1) == levels {
                ("<< >>".to_owned(), "/DeviceGray cs")
            } else {
                (
                    format!("<< /XObject << /N {} 0 R >> >>", level.saturating_add(6)),
                    "/N Do /N Do",
                )
            };
            objects.push(format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources {resources} \
                 /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ));
        }
        let mut file = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(file.len());
            file.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = file.len();
        let mut table = format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in offsets {
            writeln!(table, "{offset:010} 00000 n ").expect("a String takes every write");
        }
        file.extend_from_slice(table.as_bytes());
        file.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len().saturating_add(1)
            )
            .as_bytes(),
        );
        file
    }

    /// The window states no allowance of nested content streams, so ADR 1809 holds on its read:
    /// a fan-out twelve deep is read at each of its 2^12 - 1 placements and nothing is refused.
    /// The headless hosts' allowance (ADR 6709) never reaches this path.
    #[test]
    fn the_windows_read_of_a_fan_out_is_charged_no_allowance() {
        let document = std::sync::Arc::new(
            pdf_syntax::Document::open(fan_out(12)).expect("the fixture opens"),
        );
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .expect("the fixture has a page");
        let view = pdf_model::view::ViewState::of(&document);
        assert_eq!(view.form_entry_allowance(), None);
        let read = super::first_read(
            &document,
            page,
            &view,
            &pdf_model::FontCache::new(),
            &pdf_model::reference::Supply::NONE,
            super::Look::Whole,
        );
        assert_eq!(read.interpretation.past_form_entry_allowance(), None);
        assert!(read.reports.is_empty(), "{:?}", read.reports);
        assert_eq!(read.interpretation.form_entries, (1 << 12) - 1);
    }
    use super::raster_extent;
    use pdf_render::{DisplayList, Point, Rect, Size, TargetSpec};

    /// §12.3.2.2's bounding box is cut to the page, and the clause says so in the sentence
    /// after the one every implementation quotes.
    ///
    /// The display list is not clipped to the box the page is displayed in — `interpret` puts
    /// that box at the origin — so ink outside it reaches `content_bounds` and would otherwise
    /// decide a `/FitB`'s magnification. Three cases: a box inside the page is its own answer,
    /// a box hanging off every side becomes the page's, and a box *entirely* outside leaves
    /// the forms with nothing, which is the same fallback as a page covering nothing.
    #[test]
    fn a_bounding_box_is_cut_to_the_page_it_is_on() {
        let page = Size {
            width: 200.0,
            height: 100.0,
        };
        let box_ = |x0: f32, y0: f32, x1: f32, y1: f32| {
            Some(Rect {
                min: Point::new(x0, y0),
                max: Point::new(x1, y1),
            })
        };
        assert_eq!(
            content_box(box_(10.0, 20.0, 30.0, 40.0), page),
            box_(10.0, 20.0, 30.0, 40.0),
            "a bounding box inside the page is the bounding box"
        );
        assert_eq!(
            content_box(box_(-50.0, -10.0, 260.0, 130.0), page),
            box_(0.0, 0.0, 200.0, 100.0),
            "every side outside the page takes the page's side instead"
        );
        assert_eq!(
            content_box(box_(210.0, 20.0, 260.0, 40.0), page),
            None,
            "ink entirely off the page leaves the /FitB forms the page box"
        );
        assert_eq!(content_box(None, page), None);
    }

    /// The place a page is given and the frame drawn for it are one number at every magnification,
    /// not merely rounded the same way: everything this crate places over a frame (the focus
    /// ring, selection quads, the scroll clamp) is positioned from the first and drawn over the
    /// second (ADR 0118), and a window takes a frame of another size for an old one (ADR 9945).
    ///
    /// The whole percentages a person may type, on sheets whose sides come to a whole number of
    /// pixels at some of them and on one whose sides never do; the steps of the zoom command from
    /// 100 %; and the magnifications where a product taken in `f32` lands past an integer.
    #[test]
    fn the_page_extent_agrees_with_the_target_a_frame_is_drawn_at() {
        let percentages = (10_u16..=800).map(|percent| f32::from(percent) / 100.0);
        let steps = (-13..=12).map(|step| 1.25_f32.powi(step));
        let edges = [
            0.02,
            0.333_333_3,
            1.000_000_1,
            1.9008,
            7.3,
            23.15,
            40.0,
            63.999,
            64.0,
        ];
        // A device that shows 96 or 192 pixels to the inch multiplies each of them again.
        let magnifications: Vec<f32> = percentages
            .chain(steps)
            .chain(edges)
            .flat_map(|zoom| [zoom, zoom * (96.0 / 72.0), zoom * 1.25])
            .collect();
        for (width, height) in [
            (595.276, 841.89),
            (612.0, 792.0),
            (595.0, 842.0),
            (842.0, 595.0),
            (792.0, 612.0),
        ] {
            let size = Size { width, height };
            let list = DisplayList::new(size);
            for &magnification in &magnifications {
                let target = TargetSpec::for_page(&list, magnification, u64::MAX)
                    .expect("every magnification here is inside MAX_EXTENT");
                assert_eq!(
                    raster_extent(size, magnification),
                    (target.width, target.height),
                    "{width} by {height} at {magnification}"
                );
            }
        }
        // 595 × 0.8 is 476 exactly, and 612 × 96 ÷ 72 is 816: ADR 9877's whole numbers of pixels.
        assert_eq!(raster_extent(Size::new(595.0, 842.0), 0.8), (476, 674));
        assert_eq!(
            raster_extent(Size::new(612.0, 792.0), 96.0 / 72.0),
            (816, 1056)
        );
    }

    /// A preparation stopped once its outline is read places no page tree and groups no sections:
    /// the part under way ends and none after it begins (review 2317 finding C08, ADR 6805). The
    /// boundary is chosen by the test, through the hook `run` itself calls with nothing.
    #[test]
    fn a_preparation_stopped_after_its_outline_reads_nothing_more() {
        let Ok(bytes) = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../doc/pdf.js/test/pdfs/basicapi.pdf"),
        ) else {
            eprintln!("skipped: doc/pdf.js is not checked out");
            return;
        };
        let mut viewer = crate::Viewer::new(800, 1000, 1.0);
        viewer
            .handle(crate::Command::Open {
                id: crate::DocumentId(1),
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        let preparation = viewer.preparation().expect("the outline is still to read");
        let stop = preparation.stopper();
        let mut parts = 0_u8;
        let prepared = preparation.read_parts(|| {
            parts = parts.saturating_add(1);
            if parts == 1 {
                stop.stop();
            }
        });
        assert!(
            prepared
                .outline
                .as_ref()
                .is_some_and(|outline| !outline.is_empty()),
            "the part under way when the flag rose ends"
        );
        assert!(prepared.indices.is_none(), "no part begins after the flag");
        assert!(prepared.sections.is_none(), "no part begins after the flag");
        assert!(prepared.labels.is_none(), "no part begins after the flag");
        viewer.prepared(prepared).for_each(drop);
        assert!(
            viewer.preparation().is_some(),
            "the page tree is still to place, at first use"
        );
    }
}
