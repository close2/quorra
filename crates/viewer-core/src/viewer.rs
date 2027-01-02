//! The state machine itself: one [`Viewer`] whose behaviour is written in one module per concern.
//!
//! This file holds what is shared by all of them — the state, the identities a host holds, the
//! bounds, and `act`, the one place a command is routed. Each module beside it adds an `impl
//! Viewer` for one concern, and what a sibling calls is `pub(super)`:
//!
//! | module | concern |
//! |---|---|
//! | `opening` | a document taken in, page one interpreted, a finished render installed |
//! | `layout` | zoom, scroll and `settle`, the one place a render is scheduled |
//! | `navigation` | page turns, presentation, the clock and the events a page raises |
//! | `pointer` | §12.5.5's appearances, §12.6.3's triggers and a release's activation |
//! | `outcomes` | what an interaction asked of the host and what the host answered |
//! | `editing` | fields and annotations changed, saved and extracted, and the focus |
//! | `printing` | the pages a host prints and the conversion a person asked for |
//! | `search` | find |
//! | `geometry` | page space to device space and back |
//! | `accessibility` | §14.7's elements and the controls none names |
//! | `answers` | `Viewer::query` and what it assembles |
//! | `media` | a clip handed to the host |
//! | `scripts` | what a document's scripts asked of the viewer, carried out |
//! | `anticipation` | page one drawn from the first bytes, on another thread |

use std::collections::BTreeMap;
use std::sync::Arc;

#[cfg(doc)]
use crate::Rendered;
use crate::command::{Command, Selection as CommandSelection};
use crate::event::{Event, Extraction};
use crate::interact;
use crate::open::{Doing, Open};
use crate::select::Matching;

mod accessibility;
pub(crate) mod allowance;
mod answers;
mod anticipation;
mod authorizing;
mod earlier_states;
mod editing;
mod geometry;
mod history;
mod layout;
mod looking;
mod media;
mod navigation;
mod opening;
mod outcomes;
pub(crate) mod page_fields;
mod pointer;
mod printing;
mod read_ahead;
mod scripts;
mod search;
mod signed_revision;

pub use self::anticipation::{Anticipated, Anticipating, Foreseen, ReadOut, Reader};
pub use self::earlier_states::{Did, EarlierState, Listed};
pub use self::editing::NOTHING_TO_SAVE;
use self::editing::{form_selection, opened_list};
use self::layout::damage;
pub(crate) use self::layout::px;
pub(crate) use self::media::FormClock;
pub use self::navigation::SIGNATURES_BEING_CHECKED;
pub use self::read_ahead::{AheadRead, Arrived, ReadAhead};

/// Pixel budget for one rendered page.
///
/// Page dimensions come from the document and the scale from the viewport, so the product needs
/// a bound: a page claiming absurd dimensions must fail to render rather than ask for all
/// available memory. A page over the budget is *named* rather than quietly drawn smaller — a
/// silent cap is a defect, not safety.
///
/// **It bounds an allocation, so it applies where one happens.** A tier-1 host takes a
/// [`Rendered::Raster`] of the whole page and this is its size limit. A tier-2 host draws the
/// page onto its own surface at *window* size and keeps no pixels of ours (`viewer-ui` does
/// exactly that), so a raster of this size is never built for it — and refusing its render
/// request against this number refused pages that nothing was going to allocate, which is what
/// a person zooming in saw. `Viewer::holds_rasters` is which of the two is being talked to.
///
/// **A host that answers [`Rendered::Listed`] is still the first of the two**, and that is the
/// point of that outcome rather than an accident of it: taking one page's display list says
/// nothing about the next page, so the bound stays on. `viewer-confined`'s worker mixes the two
/// arms page by page under an address-space ceiling, where an unbounded raster is a kill rather
/// than a refusal.
///
/// The bounds that are not about allocation stay unconditional, and `TargetSpec::for_page`
/// applies them to every caller: a dimension over [`pdf_render::MAX_EXTENT`] is an `f32`
/// precision limit, and a degenerate one is a target that cannot exist.
///
/// **Public because a host that confines this crate has to do arithmetic with it.**
/// `viewer-confined` runs a viewer under an address-space ceiling and has to know how much of
/// that ceiling a page's pixels may claim before it can say how large a document it can accept.
/// Copying the number into that crate would be a number that can drift; exporting it is the same
/// bound read from one place, which is what `pdf_sandbox`'s own ceiling was derived from.
pub const MAX_PIXELS: u64 = 1 << 28;

/// Most `setFocus` requests one command carries out: a script that asks for the focus, and the
/// `/Fo` script of the field it reaches asking once more, with room; past it the request is
/// dropped, so a ring of focus scripts costs one command four hops and no more (ADR 1615).
const MAX_FOCUS_HOPS: usize = 4;

/// Most `this.pageNum` turns one command carries out, for [`MAX_FOCUS_HOPS`]'s reason: a page's
/// `/O` script may turn the page again, and a ring of them costs one command four turns (ADR 1643).
const MAX_PAGE_TURNS: usize = 4;

/// Why the page is being turned, which ISO 32000-2 §12.4.4 makes two different questions.
///
/// Not a message and deliberately not one: a host says which page it wants, and whether the
/// request came from a person is something this crate knows without being told — every command is
/// a person's, and the one turn that is not comes from §12.4.4.1's own clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// A person asked: an arrow key, a link, a panel row, a fragment identifier.
    ///
    /// §12.4.4.2's "the user requests to navigate", which is what a page's navigation nodes
    /// answer before the page does.
    Requested,
    /// §12.4.4.1's `/Dur` ran out, which is a presentation advancing itself and not a request.
    Automatic,
}

/// A host's name for one open document.
///
/// The host's rather than the viewer's, so that a host can open a file and refer to it in the
/// same breath without waiting for an event to come back and tell it what the document is
/// called. Opening twice under one identity replaces the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentId(pub u64);

/// A document in front of the viewer and the file it is of ([`Viewer::in_front`]). Two are equal where
/// neither has changed: a document's name outlives the file under it, so the name alone does not say.
#[derive(Debug, Clone)]
pub struct InFront {
    /// The document's name.
    document: DocumentId,
    /// The file.
    file: TheFile,
}

/// The file an [`InFront`] is of. Held, so that no other can take its address while that stands.
#[derive(Debug, Clone)]
enum TheFile {
    /// One this viewer reads.
    Read(Arc<pdf_syntax::Document>),
    /// One a viewer behind a pipe reads, by what the host keeps for it.
    Elsewhere(FileElsewhere),
}

/// What a host whose viewer is behind a pipe keeps for one file it had opened there, so that its
/// [`InFront`]s can say whether two are of the same one: a clone is the same file, and another
/// [`Self::new`] is another.
#[derive(Debug, Clone, Default)]
pub struct FileElsewhere(Arc<()>);

impl FileElsewhere {
    /// A file that is no other.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl InFront {
    /// `document` over `file`, for a host whose viewer is behind a pipe and has no
    /// [`Viewer::in_front`] to ask.
    #[must_use]
    pub const fn elsewhere(document: DocumentId, file: FileElsewhere) -> Self {
        Self {
            document,
            file: TheFile::Elsewhere(file),
        }
    }

    /// The document's name.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        self.document
    }
}

impl PartialEq for InFront {
    fn eq(&self, other: &Self) -> bool {
        self.document == other.document
            && match (&self.file, &other.file) {
                (TheFile::Read(one), TheFile::Read(two)) => Arc::ptr_eq(one, two),
                (TheFile::Elsewhere(one), TheFile::Elsewhere(two)) => Arc::ptr_eq(&one.0, &two.0),
                _ => false,
            }
    }
}

impl Eq for InFront {}

/// Identifies one render request and the answer to it.
///
/// Opaque, and deliberately not a page number: two renders of one page at two zooms are two
/// requests, and the second must not be satisfied by the first arriving late.
///
/// **A viewer mints its own, and a host may mint some too** ([`Self::of_the_host`]). A host whose
/// viewer is behind a pipe is sent a page's marks and draws them itself, through the same
/// [`RenderRequest`](crate::RenderRequest) as every page is drawn from; that request answers nothing
/// the viewer asked, so its name is the host's to give (ADR 10460). The two never meet: a host's
/// token is equal to no viewer's, and a viewer handed one by mistake drops it as it drops an answer
/// to a question it has asked again since.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RenderToken(u64);

impl RenderToken {
    /// Set in every token a host mints and in none a viewer does. A viewer counts its own up from
    /// zero, one for each page it asks to have drawn, and does not live to reach this one.
    const HOST: u64 = 1 << 63;

    /// The host's own token number `count`, for a request the host makes itself.
    ///
    /// Equal counts are equal tokens, so a host counts its requests as the viewer counts its own:
    /// one number for each, never used again. The top bit of `count` is not kept.
    #[must_use]
    pub const fn of_the_host(count: u64) -> Self {
        Self(count | Self::HOST)
    }
}

/// The viewer: documents, where they are being looked at, and what needs drawing.
///
/// Deliberately not [`Default`]: a viewer with no viewport renders nothing, so a host that
/// constructs one has to say how large its window is before anything can appear, and
/// [`Viewer::new`] taking the size is what makes that impossible to forget.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts about one viewer, each read in one place and none of them a \
              state: whether a trigger is being raised, whether a step is under way, whether this \
              host takes rasters at all, and §10.8.3's answer"
)]
pub struct Viewer {
    /// Every open document.
    documents: BTreeMap<DocumentId, Open>,
    /// Which one commands apply to.
    focused: Option<DocumentId>,
    /// Whether the pointer's button is down: a `Pressed` has arrived and its `Released` has not.
    ///
    /// The pointer's state rather than a document's, and apart from `Open::pressed_on` because a
    /// press may land on no annotation at all. §12.5.5's rollover "shall be used when the user
    /// moves the cursor into the annotation's active area without pressing the mouse button", so
    /// a move with the button down shows no rollover whatever it was pressed on (ADR 1370's
    /// press state, completed).
    button_down: bool,
    /// The document that button went down in, until it comes up. A drag moves the end of a selection in
    /// that one alone: the pointer's way to the release goes on after another document has come to the
    /// front, whose own selection is no part of it (ADR 10373).
    pressed_in: Option<InFront>,
    /// The document that was in front as the last one to open took its place.
    opened_over: Option<DocumentId>,
    /// What was signed of a document that was looked at so ([`Command::AsSigned`]).
    looking: Option<looking::Looking>,
    /// The viewport in device pixels.
    viewport: (u32, u32),
    /// Device pixels per logical pixel.
    scale: f32,
    /// The next token, which only ever increases.
    next_token: u64,
    /// Whether §12.6.3's page-scoped events are being raised right now.
    ///
    /// The bound on a cascade. See [`Self::page_events`].
    raising: bool,
    /// Whether §12.4.4.2's navigation nodes are being walked right now.
    ///
    /// The same bound one clause over, and the clause itself says why one is needed: "\[i]f NA
    /// specifies an action that navigates to another page, the following actions for navigating to
    /// another page take place, and Next should not be present". *Should*, addressed to a
    /// producer — so a file that states both has stated a walk that arrives at a page whose own
    /// `/PresSteps` would walk again, and a reader may not take a producer's advice as a bound.
    stepping: bool,
    /// Whether the arrangement's unread pages are left for the host to read, for the length of
    /// one [`Self::handle_unread`] (ADR 1871).
    unread: bool,
    /// The page whose read a host is running on a thread of its own, which no `settle` reads in
    /// the meantime ([`Self::read_out`], ADR 2344).
    out: Option<anticipation::Out>,
    /// The next [`Self::out`]'s serial, which only ever increases.
    next_out: u64,
    /// The page a host is reading ahead of the reader ([`Self::read_ahead`], ADR 4227), which
    /// a command that no longer wants it cancels (ADR 10246).
    ahead: Option<read_ahead::AheadOut>,
    /// Whether the host says §12.4.4's presentation is running.
    ///
    /// Held here rather than per document for [`Self::delegated`]'s reason: it is a fact about the
    /// *window*, and a program showing a slide show is showing one whatever it has open. What it
    /// decides is §12.4.4.2's NOTE 3 — whether the navigation nodes are respected at all — and it
    /// is a value only a host can supply, because full screen is chrome and chrome is the host's.
    presenting: crate::PresentationMode,
    /// Whether the host takes whole-page pixels from this crate — which is what [`MAX_PIXELS`]
    /// bounds, and the only case in which it should be applied.
    ///
    /// True until a host answers [`Rendered::Presented`], because a viewer that has not been
    /// told otherwise must assume it will be asked to hold a raster. A tier-2 host settles it
    /// on its first frame, which it draws at an opening magnification where the budget is not
    /// in question — so the conservative start costs nothing and the tier is never guessed.
    ///
    /// **[`Rendered::Listed`] deliberately does not move it.** That outcome is one page's, and a
    /// host answering it for one page and [`Rendered::Raster`] for the next is a host this
    /// crate is still holding pixels for.
    holds_rasters: bool,
    /// What the host does with a page whose whole raster would be past [`MAX_PIXELS`]
    /// ([`crate::Command::Oversize`], ADR 1892): refused until a host says it draws such a page
    /// from its list, as much of it as its window shows.
    oversize: crate::Oversize,
    /// What this reader does with the restrictions a document asserts over it.
    ///
    /// The whole of the policy `CLAUDE.md`'s "a document's restrictions are the reader's to set"
    /// asks for: one value, held here rather than deduced anywhere, set by
    /// [`Command::Restrict`] and asked **once per operation** in [`Self::standing`] — one level
    /// per operation, every one of them `Off` until a host says otherwise. ADR 0212, ADR 1144.
    ///
    /// **The window's levels, which one document may depart from.** `Open::restrictions` is that
    /// departure and [`crate::RestrictionPolicy::under`] is where the two meet; this value is what
    /// a document inherits when it opens and what the next one opened goes back to (ADR 1145).
    restrictions: crate::RestrictionPolicy,
    /// Whom this reader believes — §12.8.1's third question, which no state machine over a file
    /// can answer for itself.
    ///
    /// The whole of the policy ADR 1039 made a host's, supplied by [`Command::Trust`] and read
    /// when a document is asked what it says about itself. Defaults to no anchors at all, which is
    /// what every host in this tree supplied before the command existed.
    trust: Arc<crate::TrustPolicy>,
    /// Whether the host makes a signed document's report on a thread of its own
    /// ([`Self::reports_beside`]).
    reports_beside: bool,
    /// Whether a search waits for a page the host is reading ([`Self::searches_beside_the_read`]).
    searches_beside: bool,
    /// How strictly a search reads its words ([`Self::match_as`]).
    matching: Matching,
    /// §7.6.5.1's certificate and key, as [`Command::Recipient`] last supplied them, and none until
    /// a host does (ADR 2822). Read by an open only after the file has said it needs one.
    recipient: Option<crate::RecipientSecret>,
    /// What arrived on its own while a print job ran and would have changed the document it
    /// prints, in arrival order, carried out once the job ends ([`Self::held_by_the_print`]).
    print_held: Vec<Command>,
    /// Whether a document's scripts run — RFC 0008 section 6.3's level, as [`Command::Scripts`]
    /// last supplied it, and [`crate::Scripting::Off`] until a host says otherwise (ADR 1616).
    scripting: crate::Scripting,
    /// What each document's memo of decoded rasters and parsed profiles may hold, in bytes, as
    /// [`Command::MemoBudget`] last said: [`pdf_model::content::MEMO_BUDGET`] until a host says
    /// otherwise (`doc/questions/A1283`, ADR 4171).
    memo_budget: usize,
    /// How long one sequence of a document's scripts may run, as [`Command::SequenceBudget`] last
    /// said: [`pdf_model::view::MAX_SEQUENCE_TIME`] until a host says otherwise (ADR 7389).
    sequence_budget: std::time::Duration,
    /// What the window's keyboard holds, as [`Command::Keys`] last said: none down until a host
    /// says otherwise (ADR 1771).
    keys: pdf_model::view::Keys,
    /// Who draws §12.7's form widgets, as the host has said (§6.3.2.2).
    ///
    /// Held here rather than per document because it is a fact about the *host*: a program that
    /// places native controls over a page places them over every page of every document it shows.
    /// Pushed into each document's [`pdf_model::view::ViewState`] in [`Self::settle`], which is
    /// the same route [`pdf_model::view::ViewState::set_magnification`] takes and for the same
    /// reason — rule 1 makes that state the only channel into interpretation. ADR 0245.
    delegated: pdf_model::view::WidgetAppearances,
    /// Whether a page nobody has seen is first read for a first look ([`Self::takes_a_first_look`]).
    first_look: bool,
    /// §8.11.4.4's answers about this reader: who they are, and what language this is in.
    ///
    /// The eighth host-supplied policy value, held here for `delegated`'s reason — it is a fact
    /// about the *host* and not about any one file — and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::Audience`], which is the only channel into
    /// interpretation rule 1 allows. [`pdf_model::optional_content::Audience::NONE`] until a
    /// host says otherwise. ADR 1106.
    audience: pdf_model::optional_content::Audience,
    /// What the host's clock says, for Table 166's `/M` on what a save writes.
    ///
    /// The ninth host-supplied policy value, held here for `audience`'s reason — it is a fact
    /// about the *host's machine* and not about any one file — and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::Clock`], which is where the writer reads it.
    /// `None` until a host says otherwise, under which no annotation this program writes carries
    /// the entry. ADR 1160.
    clock: Option<pdf_syntax::Date>,
    /// The name the reader asked to be known by, for Table 172's `/T` on what a save writes.
    ///
    /// Held here for `clock`'s reason and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::Author`]. `None` until a host says otherwise,
    /// under which no annotation this program writes carries the entry. ADR 4175.
    author: Option<String>,
    /// The language the reader types in, for §14.9.2.2's `/Lang` on what a save files from it.
    ///
    /// Held here for `author`'s reason and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::TypingLanguage`]. `None` until a host says
    /// otherwise. ADRs 4941, 4957.
    typing_language: Option<pdf_model::view::LanguageTag>,
    /// Whether §10.8.3's separation simulation is what this reader has asked for.
    ///
    /// The tenth host-supplied policy value, held here for `clock`'s reason — it is a fact about
    /// the *reader* and not about any one file — and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::Separations`], which is the only channel
    /// into interpretation rule 1 allows. `false` until a host says otherwise, under which
    /// §10.8.2's alternate space and tint transform are what every colour is drawn through.
    /// ADR 1228.
    separations: bool,
    /// Whether §14.11.2.2's guidelines are what this reader has asked to see.
    ///
    /// Held here for `separations`' reason and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::Guidelines`]. `false` until a host says
    /// otherwise, under which no page carries one. ADR 2440.
    guidelines: bool,
    /// The arrangement of a document that states none, by [`Command::LayoutWhereUnstated`]:
    /// Table 29's default until a host says otherwise. ADR 11241.
    layout_where_unstated: pdf_model::viewer_preferences::PageLayout,
    /// Whether text under a `/Font` entry that is null is what this reader has asked to see drawn.
    ///
    /// Held here for `separations`' reason and pushed into each document's
    /// [`pdf_model::view::ViewState`] by [`Command::NullFontSubstitute`]. `false` until a host says
    /// otherwise, under which such text draws nothing and the page says why. ADR 2612.
    null_font_substitute: bool,
    /// Whether the host plays a RIFF WAVE clip itself, held for `separations`' reason and pushed
    /// into each document's [`pdf_model::view::ViewState`] by [`Command::PlaysHere`] (ADR 3350).
    plays_here: bool,
    /// Whether the host shows video itself too, [`Command::ShowsVideoHere`] (ADR 3538).
    shows_video_here: bool,
    /// What the host's windows can do for a clip, [`Command::OpensMediaWindows`] (ADR 3585).
    media_windows: pdf_model::media::Screens,
    /// The name the next document opened **beside** the one showing would be called by.
    ///
    /// The eleventh host-supplied policy value, held here for `separations`'s reason — it is a
    /// fact about the *window* rather than about any one file — and set by [`Command::Beside`].
    /// `None` until a host says otherwise, under which Table 203's and Table 204's `/NewWindow
    /// true` is answered by a destination that replaces the document it was reached from, said out
    /// loud. Taken rather than read when one is opened under it, so a host offers a name per tab.
    /// ADR 1263.
    beside: Option<DocumentId>,
    /// The same, for a document another viewer opens ([`Command::OpensElsewhere`]).
    elsewhere: Option<DocumentId>,
    /// A document read whose processing §12.11.6 put to the reader, until [`Command::Answer`].
    ///
    /// Beside the open documents rather than among them: one may be open under the same name, and a
    /// question about another file ends nothing of it (ADR 9569).
    arriving: BTreeMap<DocumentId, Arriving>,
    /// What this viewer asked and has not been answered, by which an answer is known to be about
    /// the file its question was about (ADR 9837).
    questions: crate::questions::Questions,
    /// A file a document named that asked for §7.6.4.1's password, and the name it was asked under.
    ///
    /// Held here rather than on the source document because the retry is `Command::Open` under
    /// that name, which is the route every document a host names takes: the host answers the
    /// prompt with the file's own bytes and a password, and what the request named is applied to
    /// the file that opens. Taken by the next open of any name, so a jump a person walked away
    /// from never lands on a document opened later (ADRs 1332, 1335).
    locked: Option<Hold>,
    /// §8.10.4's target documents, parsed once for every document this viewer holds.
    ///
    /// Handed to each [`Open`] as it is created, so that a document opened after
    /// [`Command::References`] gets the same supply as one opened before it — which is
    /// [`Command::Restrict`]'s rule for every host-supplied policy value.
    references: Arc<pdf_model::reference::Supply>,
    /// The files [`Command::References`] offered that this reader will not import from.
    ///
    /// Kept rather than raised as an event: a refusal is a fact about the *host's* input and not
    /// about any document, so the party that sent the command is the party that asks. See
    /// [`Self::reference_refusals`].
    reference_refusals: Vec<pdf_model::reference::Refusal>,
}

/// Whose doing it is where `command` leads the document to move its own fields (ADRs 10051, 10106).
///
/// A person's is a press, a control activated, the focus moved, or a file they chose, allowed or
/// were sent in answer to a submission of theirs — and that submission's end without one. What a
/// turned page or a timer sets off is the document's own.
fn doing(command: &Command) -> Doing {
    match command.bare() {
        Command::Pointer { action, .. } if *action != crate::PointerAction::Moved => Doing::Persons,
        Command::Activate(_)
        | Command::Focused(_)
        | Command::Answer { .. }
        | Command::Supply { .. }
        | Command::SupplyFor { .. }
        | Command::Respond { .. }
        | Command::Unanswered { .. } => Doing::Persons,
        Command::AnswerScript { .. } => Doing::Answers,
        _ => Doing::Documents,
    }
}

/// Says to a document's view state whether the reader's level for Table 227's and Table 167's
/// `ReadOnly` lifts them: anything but `on`, at which a press, a keyboard and a fill reach a
/// read-only field or annotation and the edit is asked at that level (ADR 4007).
fn reach_read_only(open: &mut Open, window: crate::RestrictionPolicy) {
    let level = window
        .under(open.restrictions)
        .level(pdf_model::restriction::Operation::ChangeReadOnly);
    if open
        .view
        .reach_read_only(level != crate::RestrictionLevel::On)
    {
        // What responds to the pointer is part of what a hover draws (ADR 3413).
        open.stale();
    }
}

/// Says to a document's view state the reader's level for Table 99's `/Locked`, so that a script's
/// layer switch is asked under it as the person's switch from a layer panel is (ADR 8103).
fn reach_locked_layers(open: &mut Open, window: crate::RestrictionPolicy) {
    let level = window
        .under(open.restrictions)
        .level(pdf_model::restriction::Operation::SwitchLockedLayer)
        .level();
    open.view.reach_locked_layers(level);
}

/// A file held for §7.6.4.1's password, with the two names it is about.
#[derive(Debug)]
struct Hold {
    /// The name the prompt was raised under, which the retry's `Command::Open` names.
    asked: DocumentId,
    /// The document whose request named the file.
    source: DocumentId,
    /// What the file was named for.
    locked: Box<interact::Locked>,
}

/// How a document that has been read was reached. One an action named, either way, may not take
/// unsaved edits with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// A host named it.
    Host,
    /// An action named it, and a host opened it with the password it asked for.
    LinkAfterPassword,
    /// An action reached it, and it replaces the document it was reached from or opens beside that.
    Link,
}

/// A document read whose processing §12.11.6's question is about.
#[derive(Debug)]
struct Arriving {
    /// The document, adopted and nothing more.
    open: Open,
    /// Annex O's fragment it was opened with.
    fragment: Option<String>,
    /// How it was reached, which is how it is opened.
    route: Route,
    /// What is said once the document opens: of the place the action named, or of the signature
    /// whose signed revision it is.
    placed: Option<String>,
    /// What [`Command::Reopened`] said of it: whether it was presented before, and the answer about
    /// its scripts.
    reopened: Option<(bool, Option<bool>)>,
    /// The view [`Command::View`] goes back to, where no document was open to show it.
    view: Option<crate::Viewing>,
}

impl Arriving {
    /// `open`, of which nothing was said since it was read.
    fn of(open: Open, fragment: Option<&str>, route: Route, placed: Option<String>) -> Self {
        Self {
            open,
            fragment: fragment.map(str::to_owned),
            route,
            placed,
            reopened: None,
            view: None,
        }
    }
}

impl Viewer {
    /// A viewer with nothing open, looking at a viewport of the given size.
    ///
    /// `width` and `height` are device pixels and `scale` is device pixels per logical pixel;
    /// [`Command::Resize`] changes all three later. A `scale` that is not a finite positive number
    /// is taken as 1.0.
    #[must_use]
    pub fn new(width: u32, height: u32, scale: f32) -> Self {
        Self {
            documents: BTreeMap::new(),
            focused: None,
            button_down: false,
            pressed_in: None,
            opened_over: None,
            viewport: (width, height),
            scale: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
            looking: None,
            next_token: 0,
            raising: false,
            stepping: false,
            unread: false,
            out: None,
            next_out: 0,
            ahead: None,
            presenting: crate::PresentationMode::default(),
            holds_rasters: true,
            oversize: crate::Oversize::Refused,
            restrictions: crate::RestrictionPolicy::default(),
            trust: Arc::default(),
            reports_beside: false,
            searches_beside: false,
            matching: Matching::default(),
            scripting: crate::Scripting::Off,
            memo_budget: pdf_model::content::MEMO_BUDGET,
            sequence_budget: pdf_model::view::MAX_SEQUENCE_TIME,
            keys: pdf_model::view::Keys::default(),
            delegated: pdf_model::view::WidgetAppearances::default(),
            first_look: false,
            audience: pdf_model::optional_content::Audience::NONE,
            clock: None,
            author: None,
            typing_language: None,
            separations: false,
            guidelines: false,
            layout_where_unstated: pdf_model::viewer_preferences::PageLayout::SinglePage,
            null_font_substitute: false,
            plays_here: false,
            shows_video_here: false,
            media_windows: pdf_model::media::Screens::default(),
            beside: None,
            elsewhere: None,
            arriving: BTreeMap::new(),
            questions: crate::questions::Questions::default(),
            locked: None,
            references: Arc::new(pdf_model::reference::Supply::none()),
            reference_refusals: Vec::new(),
            recipient: None,
            print_held: Vec::new(),
        }
    }

    /// Performs one command and returns everything it caused.
    ///
    /// The events are returned rather than delivered, so that a host decides when they are
    /// looked at and this crate never calls into one. A command that changes nothing produces
    /// nothing — an empty iterator is a normal answer and not a failure.
    pub fn handle(&mut self, command: Command) -> impl Iterator<Item = Event> + use<> {
        let mut events = Vec::new();
        let command = self.mind_the_look(command, &mut events);
        // A read ahead ends here where the command may make its page another one, and below, once the
        // command is carried out, where the view no longer comes to the page (ADR 10246).
        self.mind_the_read_ahead_before(&command);
        let Some(command) = self.held_by_the_print(command, &mut events) else {
            return events.into_iter();
        };
        let doing = doing(&command);
        let moves = read_ahead::Moves::by(&command, self.focused());
        self.act(command, &mut events);
        self.keep_what_the_documents_did(doing);
        self.release_what_the_print_held(&mut events);
        self.apply_resumed_scripts(doing);
        self.carry_out_page_requests(&mut events);
        self.carry_out_focus_requests(&mut events);
        self.carry_out_view_requests(&mut events);
        self.carry_out_bookmark_requests(&mut events);
        self.carry_out_script_requests(&mut events);
        self.say_what_scripts_said(&mut events);
        self.ask_about_scripts(&mut events);
        self.send_form_submits(&mut events);
        self.put_script_questions(&mut events);
        self.ask_for_sounds(&mut events);
        self.keep_what_the_documents_did(doing);
        self.end_the_act();
        self.say_unsaved_marks(&mut events);
        self.settle(&mut events);
        // A scroll into a page of another size changes how large every page is drawn once it has been
        // laid out, and that may bring another page on. Where the host reads the pages, it learns of
        // that one now, and not from the `settle` that would read it in place (ADR 10404).
        if self.unread && self.came_to_another_size() {
            self.settle(&mut events);
        }
        self.say_whether_the_files_moved(&mut events);
        self.say_whether_the_layers_moved(&mut events);
        self.say_the_report_that_waited(&mut events);
        self.mind_the_read_ahead(moves);
        for open in self.documents.values_mut() {
            open.allowance.renew();
        }
        let arriving = &self.arriving;
        self.questions
            .number(&mut events, |id| arriving.contains_key(&id));
        self.as_the_host_names_it(&mut events);
        events.into_iter()
    }

    /// `command` where it may be carried out: every command that answers no question, and an answer
    /// whose question still waits. One whose question went with its file is dropped, since what it
    /// would release now is the next file's, and said where it would have released something
    /// (ADR 9837).
    fn the_answer(
        &mut self,
        command: Command,
        events: &mut Vec<Event>,
    ) -> Option<(Command, crate::questions::Settled)> {
        let (settled, command, why) = match command {
            Command::InAnswerTo { question, answer } => {
                let answer = match (*answer, self.questions.document(question)) {
                    (Command::Supply { purpose, bytes }, Some(document)) => Command::SupplyFor {
                        document,
                        purpose,
                        bytes,
                    },
                    (answer, _) => answer,
                };
                (
                    self.questions.settle(question, &answer),
                    answer,
                    crate::questions::NOTHING_ASKED,
                )
            }
            // §7.6.4.1's prompt cancelled is about the file held for it and answers no question.
            command if self.withdraws_the_held_file(&command) => {
                return Some((command, crate::questions::Settled::AsItSays));
            }
            command => {
                let settled = self.questions.settle_bare(&command, self.focused);
                // About a document that is gone, a bare answer reaches nothing and is not said:
                // `Command::SupplyFor` states it.
                if settled.is_none()
                    && let Some(document) = crate::questions::document_of(&command, self.focused)
                    && !self.documents.contains_key(&document)
                {
                    return None;
                }
                (settled, command, crate::questions::WHOSE_ANSWER)
            }
        };
        if let Some(settled) = settled {
            return Some((command, settled));
        }
        if !crate::questions::declines(&command)
            && let Some(document) = crate::questions::document_of(&command, self.focused)
        {
            events.push(Event::Reported {
                document,
                page: None,
                notes: vec![why.to_owned()],
            });
        }
        None
    }

    /// Whether `command` declines the file held for §7.6.4.1's password, whose request was answered
    /// with the file already (ADR 1345).
    fn withdraws_the_held_file(&self, command: &Command) -> bool {
        let (document, purpose) = match command {
            Command::Supply {
                purpose,
                bytes: None,
            } => (self.focused, *purpose),
            Command::SupplyFor {
                document,
                purpose,
                bytes: None,
            } => (Some(*document), *purpose),
            _ => return false,
        };
        self.locked.as_ref().is_some_and(|hold| {
            Some(hold.source) == document && hold.locked.purpose() == Some(purpose)
        })
    }

    /// Applies a command to the state, leaving what has to be *drawn* to [`Self::settle`].
    ///
    /// The split is what keeps a scheduling decision from being made twice: every command that
    /// changes what should be on the screen ends by having changed only the state, and exactly
    /// one place works out whether that means a new render.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per variant of `Command`, and the count is that enum's. Splitting it \
                  would put half the vocabulary in another function and lose the property this \
                  match rests on: the compiler naming the command nobody handled"
    )]
    fn act(&mut self, command: Command, events: &mut Vec<Event>) {
        let Some((command, settled)) = self.the_answer(command, events) else {
            return;
        };
        match command {
            // Taken apart above, and one inside another names no question of its own.
            Command::InAnswerTo { .. } => {}
            Command::Open {
                id,
                bytes,
                password,
                fragment,
            } => {
                // A held `EFOpen` attachment's answer leaves the document open (§7.6.6, ADR 9022).
                if self.answers_authorizing(id, password.is_some()) {
                    self.authorize(id, bytes, password.as_ref(), events);
                } else {
                    self.open(id, bytes, password.as_ref(), fragment.as_deref(), events);
                }
            }
            Command::Close(id) => {
                let arriving = self.arriving.remove(&id).is_some();
                // Table 200's `/WC`, "before closing a document", and XFA's `docClose`, and what
                // they said goes out before the document does (ADRs 1614, 2777).
                if let Some(open) = self.documents.get_mut(&id) {
                    let page = open.page_index;
                    open.view.run_document_scripts(
                        &open.document,
                        pdf_model::view::DocumentTrigger::WillClose,
                        page,
                    );
                    // XFA 3.3 page 388's `docClose`, "at the very end of processing", after it
                    // (ADR 2777).
                    open.view.activate_form_on_close(&open.document);
                }
                self.say_what_scripts_said(events);
                // A closing script's link or submission is asked before its document goes, since
                // a submission is composed from the document's fields (ADR 7253).
                self.carry_out_script_requests(events);
                if self.documents.remove(&id).is_some() || arriving {
                    events.push(Event::Closed(id));
                }
                self.mind_what_closed(id);
                if self.focused == Some(id) {
                    self.focused = self.documents.keys().next().copied();
                    self.announce_page(events);
                }
            }
            Command::Focus(id) => {
                if self.documents.contains_key(&id) && self.focused != Some(id) {
                    self.focused = Some(id);
                    self.announce_page(events);
                }
            }
            Command::Resize {
                width,
                height,
                scale,
            } => {
                // The frame already on screen is *not* dropped. It was drawn for a different
                // viewport and is the wrong size, and showing it until the new one arrives is
                // better than showing a person nothing while they drag a window edge.
                // `Frame::target` is what says it is stale.
                self.viewport = (width, height);
                // A scale that is not a finite positive number is no display's, so the one the
                // host did not mean is 1.0 rather than a NaN carried into every render (ADR 9053).
                self.scale = if scale.is_finite() && scale > 0.0 {
                    scale
                } else {
                    1.0
                };
                events.push(damage(self.viewport));
            }
            Command::GoTo(target) => self.turn_to(target, events),
            Command::Present(mode) => self.present(mode),
            Command::Activate(object) => self.activate(object, events),
            Command::Tick { millis } => self.tick(millis, events),
            Command::Zoom { zoom, at } => self.set_zoom(zoom, at, events),
            Command::Scroll { dx, dy } => self.scroll(dx, dy, events),
            Command::View(view) => self.restore(view, events),
            Command::History(way) => {
                self.retrace(way, events);
            }
            // Two scopes in one message (ADR 1145). The window's levels are what every document
            // inherits and what one opened afterwards gets; an override is what the focused
            // document departs from them in, for as long as it is open. A document-scoped policy
            // with nothing focused has nothing to attach to and does nothing, which is the answer
            // every other document-scoped command gives.
            Command::Restrict(scope) => {
                match scope {
                    crate::RestrictionScope::Window(policy) => self.restrictions = policy,
                    crate::RestrictionScope::Document(departures) => {
                        if let Some(open) = self.focused_mut() {
                            open.restrictions = departures;
                        }
                    }
                }
                let window = self.restrictions;
                for open in self.documents.values_mut() {
                    reach_read_only(open, window);
                    reach_locked_layers(open, window);
                }
            }
            Command::Copy => self.copy(events),
            Command::Print(printing) => self.print(printing, events),
            Command::Archive(asked) => self.archive(asked, events),
            // A document's report is a function of the file *and* of whom this reader believes, so
            // the wording already produced is no longer the wording this policy would produce.
            // `Open::about` is a `OnceLock` over exactly that function (ADR 1044), and forgetting
            // it is how "once" stays a property of the value rather than a stale answer.
            Command::Trust(policy) => {
                self.trust = Arc::new(policy);
                for open in self.documents.values_mut() {
                    open.forget_about();
                }
            }
            // The reader's identity, held for the next open: a document already open was opened
            // with the key it needed and does not need it again (ADR 2822).
            Command::Recipient(key) => self.recipient = key,
            Command::References(files) => self.supply_references(&files),
            // A script reads the keys at its event, in whichever document raises it (ADR 1771).
            Command::Keys(keys) => {
                self.keys = keys;
                for open in self.documents.values_mut() {
                    open.view.set_keys(keys);
                }
            }
            // RFC 0008 section 6.3's level, applied to every open document and to every one
            // opened afterwards — `Command::Restrict`'s rule, for its reason (ADR 1616).
            Command::Scripts(scripting) => {
                self.scripting = scripting;
                let ids: Vec<DocumentId> = self.documents.keys().copied().collect();
                for id in ids {
                    self.supply_scripts(id);
                }
            }
            // RFC 0008 section 4.2's `app.alert` and `app.response`: the answer goes to the script
            // waiting on it, and what the script did with it is ink, so the page is drawn again
            // (ADR 1628).
            Command::AnswerScript { document, answer } => {
                if let Some(open) = self.documents.get_mut(&document) {
                    if open.consent.form_alert_open {
                        // A notice has nothing to carry out (ADR 2525), except a `warning`'s,
                        // whose "No" dismisses it: a calculated field's leaves the calculated
                        // value (ADR 2697), and a script test's returns the person to the field
                        // (ADR 2698).
                        open.consent.form_alert_open = false;
                        open.go_on_with(open.consent.form_alert_act);
                        let dismissed = !matches!(
                            answer,
                            crate::ScriptAnswer::Pressed(crate::AlertButton::Yes)
                        );
                        match open.consent.form_alert_warns.take() {
                            Some(crate::scripting::Warns::Calculated(field)) => {
                                if open
                                    .view
                                    .answer_form_warning(&open.document, &field, dismissed)
                                {
                                    open.stale();
                                }
                            }
                            Some(crate::scripting::Warns::Validated(containers)) => {
                                open.view.answer_form_validation(
                                    &open.document,
                                    &containers,
                                    dismissed,
                                );
                            }
                            None => {}
                        }
                    } else if let Some(asks) = open.consent.asks.clone() {
                        open.consent.runner_question_open = false;
                        asks.answer(answer);
                    }
                }
            }
            Command::AnswerScripts { document, proceed } => {
                let asking = self.documents.get_mut(&document).is_some_and(|open| {
                    open.consent.answered.is_none() && open.consent.withheld.is_some()
                });
                if asking {
                    if let Some(open) = self.documents.get_mut(&document) {
                        open.consent.answered = Some(proceed);
                    }
                    self.supply_scripts(document);
                }
            }
            // §8.11.4.4's two categories about this reader, applied to every open document and
            // to every one opened afterwards — `Command::Restrict`'s rule, for its reason.
            // A document whose groups move is drawing something else, so its ink is superseded.
            Command::Audience(audience) => {
                self.audience = audience;
                for open in self.documents.values_mut() {
                    if open.view.set_audience(self.audience.clone()) {
                        open.stale();
                    }
                }
            }
            // Table 166's `/M`, applied to every open document and to every one opened
            // afterwards — `Command::Restrict`'s rule, for its reason. Nothing is redrawn: the
            // entry decides what a save writes and no mark on any page.
            Command::Clock(at) => {
                self.clock = at;
                for open in self.documents.values_mut() {
                    open.view.set_modification_time(at);
                }
            }
            // Table 172's `/T`, on `Command::Clock`'s rule and for its reason (ADR 4175).
            Command::Author(name) => {
                for open in self.documents.values_mut() {
                    open.view.set_annotation_author(name.clone());
                }
                self.author = name;
            }
            // ISO 14289-1 section 7.2's language, on `Command::Author`'s rule and for its reason
            // (ADRs 4941, 4957).
            Command::TypingLanguage(language) => {
                for open in self.documents.values_mut() {
                    open.view.set_typing_language(language.clone());
                }
                self.typing_language = language;
            }
            // §10.8.3's simulation, applied to every open document and to every one opened
            // afterwards — `Command::Restrict`'s rule, for its reason. Every page already
            // interpreted was interpreted for the other answer, so all of them are superseded.
            // A page refused at the old answer is asked for at the next settle, which follows
            // every command: the refusal it was said under is a refusal this host no longer makes.
            Command::Oversize(oversize) => self.oversize = oversize,
            // The memo's budget, applied to every open document and to every one opened
            // afterwards — `Command::Restrict`'s rule. A lowered budget evicts at once; what a
            // page draws is the same under any budget, so nothing is superseded (ADR 4171).
            Command::MemoBudget(bytes) => {
                self.memo_budget = bytes;
                for open in self.documents.values_mut() {
                    open.fonts.set_memo_budget(bytes);
                    let budget = open.kept_budget();
                    open.kept.fit(budget);
                }
            }
            // The scripts' sequence budget, applied to every open document and to every one
            // opened afterwards — `Command::Restrict`'s rule. It bounds the next sequence; nothing
            // drawn is superseded (ADR 7389).
            Command::SequenceBudget(budget) => {
                self.sequence_budget = budget;
                for open in self.documents.values_mut() {
                    open.view.hold_sequences_to(budget);
                }
            }
            Command::Separations(simulate) => {
                self.separations = simulate;
                for open in self.documents.values_mut() {
                    if open.view.set_separation_simulation(simulate) {
                        open.stale();
                    }
                }
            }
            // §14.11.2.2's guidelines, on `Separations`' rule: every open document and every one
            // opened afterwards, and a page interpreted for the other answer is superseded.
            Command::Guidelines(shown) => {
                self.guidelines = shown;
                for open in self.documents.values_mut() {
                    if open.view.set_guidelines(shown) {
                        open.stale();
                    }
                }
            }
            // The substitute for a null `/Font` entry, on `Separations`' rule: every open document
            // and every one opened afterwards, and a page interpreted for the other answer is
            // superseded (ADR 2612).
            Command::NullFontSubstitute(substitute) => {
                self.null_font_substitute = substitute;
                for open in self.documents.values_mut() {
                    if open.view.set_null_font_substitute(substitute) {
                        open.stale();
                    }
                }
            }
            // Which player §13.2.2's viability is judged for, on `Separations`' rule; nothing
            // drawn depends on it (ADR 3350).
            Command::PlaysHere(plays) => {
                self.plays_here = plays;
                let players = players_of(plays, self.shows_video_here);
                for open in self.documents.values_mut() {
                    open.view.set_players(players);
                }
                self.posters_on_screen(events);
            }
            Command::OpensMediaWindows(screens) => {
                self.media_windows = screens;
                for open in self.documents.values_mut() {
                    open.view.set_screens(screens);
                }
            }
            Command::ShowsVideoHere(shows) => {
                self.shows_video_here = shows;
                let players = players_of(self.plays_here, shows);
                for open in self.documents.values_mut() {
                    open.view.set_players(players);
                }
                // A window that says so once its pages are on the screen is owed their posters.
                self.posters_on_screen(events);
            }
            // Table 294's `/W` 3: the rectangle a sound plays in is painted while it plays, and the
            // page drawn again either way (ADR 3407).
            Command::PlayingIn { document, screen } => {
                let viewport = self.viewport;
                let Some(open) = self.documents.get_mut(&document) else {
                    return;
                };
                let playing = screen.map(|screen| (screen.annotation, screen.background));
                if open.view.playing_in() != playing {
                    open.view.set_playing_in(playing);
                    open.stale();
                    events.push(damage(viewport));
                }
            }
            // Table 344's snapshot, displayed while a clip associated with its rich media
            // annotation is in the players' hands, and the page drawn again at each change
            // (ADR 3889).
            Command::InHand {
                document,
                annotation,
                in_hand,
            } => {
                let viewport = self.viewport;
                let Some(open) = self.documents.get_mut(&document) else {
                    return;
                };
                if interact::rich_media_in_hand(open, annotation, in_hand) {
                    open.stale();
                    events.push(damage(viewport));
                }
            }
            // A name and nothing else: nothing is opened, nothing is drawn and no document is
            // touched, because what this carries is what the window *could* do rather than
            // something it has been asked to do (ADR 1263).
            Command::Beside(name) => self.beside = name,
            Command::OpensElsewhere(name) => self.elsewhere = Some(name),
            Command::ReachedBy { id, link } => {
                self.locked = Some(Hold {
                    asked: id,
                    source: id,
                    locked: Box::new(interact::Locked::of_a_link(*link)),
                });
            }
            Command::Answer { document, proceed }
                if settled == crate::questions::Settled::OfTheOpenFile =>
            {
                self.answer_about_the_open_file(document, proceed, events);
            }
            Command::Answer { document, proceed } => self.answer(document, proceed, events),
            // Table 29's arrangement, as the person reading has now chosen it. The scroll is
            // measured from the current page's row and a row is what has just changed, so it
            // starts again at that page's top — the same reset a page turn makes, and for the
            // same reason: carrying a distance across a change of arrangement would land a reader
            // somewhere neither they nor the document named.
            Command::Layout(layout) => {
                let viewport = self.viewport;
                let Some(open) = self.focused_mut() else {
                    return;
                };
                if open.layout != layout {
                    open.layout = layout;
                    open.scroll = (0.0, 0.0);
                }
                events.push(damage(viewport));
            }
            Command::RotateView(asked) => self.rotate_view(asked, events),
            // For the documents opened after it, by `adopt`; one that is open has its arrangement.
            Command::LayoutWhereUnstated(layout) => self.layout_where_unstated = layout,
            // Recorded here and applied in `settle`, where the magnification is: both are facts
            // about the window that have to reach every open document's view state, and a
            // document opened after this command has to get it too.
            Command::Delegate(appearances) => self.delegated = appearances,
            Command::Edit(edit) => self.edit(edit, events),
            Command::Undo => self.move_cursor(-1, events),
            Command::Redo => self.move_cursor(1, events),
            Command::BackTo(at) => self.back_to(at, events),
            Command::TakeOut(at) => self.take_out(at, events),
            Command::ShowChange(at) => self.show_change(at, events),
            Command::ShowComment { annotation, page } => {
                self.show_comment(annotation, page, events);
            }
            Command::DrawPale(annotations) => self.draw_pale(annotations),
            Command::Save => {
                if let Some(id) = self.focused {
                    self.save(id, events, None, editing::Store::AsMarked);
                }
            }
            Command::SaveRevocation => self.save_revocation(events),
            Command::SaveFreshCopy {
                document,
                protection,
            } => self.save_fresh_copy(document, protection, events),
            Command::Written { document, save } => self.written(document, save, events),
            Command::OnDisk { document } => {
                if let Some(open) = self.documents.get_mut(&document) {
                    open.on_disk();
                }
            }
            Command::OpenSignedRevision { id, of, signature } => {
                self.open_signed_revision(id, of, signature, events);
            }
            Command::AsSigned(signature) => self.look(signature, events),
            Command::OpenEarlierState { id, of, state } => {
                self.open_earlier_state(id, of, state, events);
            }
            Command::Extract { name } => self.extract(&name, Extraction::Asked, None, events),
            Command::Select(selection) => {
                let viewport = self.viewport;
                let between = match selection {
                    CommandSelection::Between { from, to } => {
                        let Some(chosen) = self
                            .focused()
                            .and_then(|open| self.words_between(open, from, to))
                        else {
                            return;
                        };
                        Some(chosen)
                    }
                    CommandSelection::All | CommandSelection::None => None,
                };
                let Some(open) = self.focused_mut() else {
                    return;
                };
                let page = open.page_index;
                // A page that is still being read has no text yet, so what was asked waits for it.
                open.selects_all_of = (matches!(selection, CommandSelection::All)
                    && open.readback(page).is_none()
                    && open.on(page).is_some())
                .then_some(page);
                open.selection = match selection {
                    // The *current* page's text, which is what "all" has always meant here — and
                    // still means, now that a **drag** may cross a page boundary and this does
                    // not. Two instruments rest on it: `selection_census` asserts that this
                    // answer is `pdf_model::Interpretation::text` byte for byte, and
                    // `pdf-retrieve`'s default answer is the same identity (ADR 0257). A selection
                    // over several pages joins their readbacks with a line break that no page
                    // states, so a command that quietly selected them would put a character into
                    // that string which neither page has. ADR 0444.
                    CommandSelection::All => open.everything_on(page),
                    CommandSelection::Between { .. } => between,
                    CommandSelection::None => None,
                };
                events.push(damage(viewport));
            }
            Command::Report => self.report_the_document(events),
            Command::Find(find) => self.find(find, events),
            Command::Focused(move_to) => self.move_focus(move_to, events),
            Command::CommitField { field, by } => {
                if let (Some(id), Some(open)) = (self.focused, self.focused_mut()) {
                    form_selection(id, open, &field, by, events);
                }
            }
            Command::CancelField { field } => self.cancel_field(&field, events),
            Command::OpeningList { field } => self.opening_list(field, events),
            Command::OpenedList { field } => {
                let viewport = self.viewport;
                if let Some(open) = self.focused_mut()
                    && opened_list(open, &field)
                {
                    events.push(damage(viewport));
                }
            }
            Command::Presented => {
                if let Some(id) = self.focused {
                    self.presented(id, events);
                }
            }
            Command::Reopened {
                document,
                presented,
                scripts,
            } => self.reopened(document, presented, scripts, events),
            Command::SetGroup { group, on } => self.set_group(group, on, events),
            Command::Pointer { at, action } => self.pointer(at, action, events),
            Command::Supply { purpose, bytes } => {
                if let Some(id) = self.focused {
                    self.supply(id, purpose, settled, bytes.as_deref(), events);
                }
            }
            Command::SupplyFor {
                document,
                purpose,
                bytes,
            } => self.supply(document, purpose, settled, bytes.as_deref(), events),
            Command::Respond {
                document,
                answers,
                source,
                format,
                bytes,
            } => {
                // The import this is the data of waits no longer, whatever becomes of the data.
                if let crate::questions::Settled::Request(place) = settled
                    && let Some(open) = self.documents.get_mut(&document)
                {
                    let _ = open.awaited.take(crate::Purpose::ImportData, place);
                }
                let import = pdf_model::action::ImportData {
                    file: source,
                    format,
                };
                self.respond(document, answers, import, &bytes, events);
            }
            Command::Unanswered { document } => self.unanswered(document),
            Command::PolicyCopy {
                document,
                policy,
                copy,
            } => self.policy_copy(document, policy, copy, events),
            Command::RevocationMaterial {
                document,
                url,
                material,
            } => self.revocation_material(document, url, material, events),
            Command::RenderReady { token, rendered } => self.rendered(token, rendered, events),
            Command::Declined {
                document,
                page,
                declined,
            } => self.declined(document, page, declined, events),
        }
    }

    /// What the focused document departs from the window's levels in, as
    /// [`crate::RestrictionScope::Document`] last set it; nothing where none is focused.
    ///
    /// For a host that is told of one operation at a time: the command carries every departure of
    /// the document, and a copy the host kept would be of the document it last set and not of the
    /// one now in front.
    #[must_use]
    pub fn departures(&self) -> crate::RestrictionOverride {
        self.focused()
            .map_or(crate::RestrictionOverride::NONE, |open| open.restrictions)
    }

    /// Whether the reader's level refuses `operation` in the document in front, before anything is asked
    /// of it: for a host that leaves out of a menu what [`crate::Event::Refused`] would be the only answer
    /// to. With an `annotation`, whether it refuses deleting, moving and resizing that one.
    ///
    /// Nothing is said and nothing changes; a level that asks or warns refuses nothing.
    #[must_use]
    pub fn refuses(
        &self,
        operation: pdf_model::restriction::Operation,
        annotation: Option<pdf_syntax::ObjectId>,
    ) -> bool {
        let Some(id) = self.focused else {
            return false;
        };
        let standing = match annotation {
            Some(annotation) => self.rearranging_standing(id, &[annotation]),
            None => self.standing(id, operation, None, None),
        };
        matches!(standing, Standing::Refuse(_))
    }

    /// The link a press at a point would follow (ISO 32000-2 §12.5.6.5), or the annotation itself where
    /// it is a link: [`crate::Query::LinkAt`] with the object named, for a host that offers to follow or
    /// delete that one.
    #[must_use]
    pub fn link(&self, holding: crate::Holding) -> Option<pdf_syntax::ObjectId> {
        let open = self.focused()?;
        match holding {
            crate::Holding::At(at) => {
                let (page, (x, y)) = self.user_space(open, at)?;
                interact::link_at(open, page, x, y)
            }
            crate::Holding::Object(object) => {
                let annotation = open.document.get(object);
                let annotation = annotation.as_dict()?;
                let subtype = open.document.get_key(annotation, "Subtype");
                (subtype.as_name()?.as_bytes() == b"Link").then_some(object)
            }
        }
    }

    /// The address a link leads to (ISO 32000-2 §12.6.4.8), for a window that names it instead of following
    /// it. `None` for a link into a document and for one that does something else.
    #[must_use]
    pub fn address_of(&self, link: pdf_syntax::ObjectId) -> Option<String> {
        let document = &self.focused()?.document;
        let annotation = document.get(link);
        let action = document.get_key(annotation.as_dict()?, "A");
        let action = action.as_dict()?;
        if document.get_key(action, "S").as_name()?.as_bytes() != b"URI" {
            return None;
        }
        match document.get_key(action, "URI") {
            pdf_syntax::Object::String(address) => {
                Some(String::from_utf8_lossy(&address).into_owned())
            }
            _ => None,
        }
    }

    /// Which of the document's signatures an annotation shows, by its place as
    /// [`Command::OpenSignedRevision`] counts them: the value of the signature field the widget belongs
    /// to (ISO 32000-2 §12.7.5.5). `None` for everything else, and for a field nobody has signed.
    #[must_use]
    pub fn signature(&self, holding: crate::Holding) -> Option<usize> {
        let open = self.focused()?;
        let widget = match holding {
            crate::Holding::At(at) => {
                let (page, (x, y)) = self.user_space(open, at)?;
                let page = open.placed_page(page)?;
                pdf_model::view::annotation_at(&open.document, page, &open.view, x, y)?
            }
            crate::Holding::Object(object) => object,
        };
        signed_revision::shown_by(open, widget)
    }

    /// The file `document` was opened from, held as this viewer holds it: what a host copies under
    /// an [`crate::Event::Appended`]. A clone names the same open file and costs a reference count.
    #[must_use]
    pub fn file_of(&self, document: DocumentId) -> Option<pdf_syntax::FileBytes> {
        self.documents
            .get(&document)
            .map(|open| open.document.bytes().clone())
    }

    /// The page of `document` that shows, from zero, and how many it has: of a document in front or
    /// behind, where [`crate::Query::CurrentPage`] answers for the one in front.
    #[must_use]
    pub fn page_of(&self, document: DocumentId) -> Option<(usize, usize)> {
        self.documents
            .get(&document)
            .map(|open| (open.page_index, open.page_count))
    }

    /// The two strings of `document`'s file identifier, ISO 32000-2 §14.4, where its trailer states
    /// them: by them a host knows a file again that has another name by now.
    #[must_use]
    pub fn identifier_of(&self, document: DocumentId) -> Option<[Vec<u8>; 2]> {
        pdf_syntax::serialize::file_identifier(&self.documents.get(&document)?.document)
    }

    /// The file `document` was opened from, where somebody signed it and something stands behind a
    /// signature: what a host compares with every version that was signed (ADR 11436). `None` for every
    /// other document, and until [`Command::Report`] was answered for this one.
    ///
    /// It is the file and not what a person changed since and has not saved, which no signature speaks of.
    #[must_use]
    pub fn file_to_compare(&self, document: DocumentId) -> Option<pdf_syntax::FileBytes> {
        signed_revision::to_compare(self.documents.get(&document)?)
    }

    /// The bytes of `document` where it is shown as it once was, by a signature or a save: a file that
    /// was whole then, and that no edit of it can change. `None` for every other document.
    #[must_use]
    pub fn as_it_was(&self, document: DocumentId) -> Option<pdf_syntax::FileBytes> {
        let open = self.documents.get(&document)?;
        open.signed_view
            .is_some()
            .then(|| open.opened.bytes().clone())
    }

    /// A number that is another one once pages were put into `document`, taken out or moved: while it is
    /// another than when a file was compared, the places found in it are of other pages than the window
    /// has. Nought as the document opens.
    #[must_use]
    pub fn pages_put_in(&self, document: DocumentId) -> usize {
        self.documents
            .get(&document)
            .map_or(0, |open| open.view.pages_stand_as())
    }

    /// Whether somebody signed `document` in a way that a later version can be compared with: once its
    /// report was made, and not for a document that is shown as it once was.
    #[must_use]
    pub fn was_signed(&self, document: DocumentId) -> bool {
        self.documents.get(&document).is_some_and(|open| {
            open.signed_view.is_none()
                && open
                    .about
                    .get()
                    .is_some_and(|about| !about.signed.is_empty())
        })
    }

    /// What a window may have to tell a person about `document`, in values and not in sentences
    /// (ADR 11213). Its signatures are among them once [`Command::Report`] was answered.
    ///
    /// Walks the document's form and lists its files, so a window asks after page one is seen.
    #[must_use]
    pub fn facts(&self, document: DocumentId) -> Option<crate::Facts> {
        self.documents.get(&document).map(crate::facts::facts)
    }

    /// Where the certificates behind the signatures of `document` say their status is to be asked for, as
    /// far as nothing at hand answers it; none until [`Command::Report`] was answered, and for a document
    /// that is not open. [`crate::Query::RevocationLocations`] is the same of the document in front, and
    /// checks the signatures for it.
    #[must_use]
    pub fn revocation_wanted(
        &self,
        document: DocumentId,
    ) -> &[pdf_signature::revocation::wanted::Wanted] {
        self.documents
            .get(&document)
            .and_then(|open| open.about.get())
            .map_or(&[], |about| about.revocation.as_slice())
    }

    /// How each signature somebody made of the document in front stands, in the order they were made; none
    /// until [`Command::Report`] was answered. [`Self::facts`] has the same beside everything else, and
    /// walks the form for it: this costs nothing, so a window may ask at every frame.
    #[must_use]
    pub fn signed(&self) -> &[crate::SignedBy] {
        self.focused()
            .and_then(|open| open.about.get())
            .map_or(&[], |about| about.signed.as_slice())
    }

    /// The certificate of [`Command::Recipient`], which is the reader's own (ISO 32000-2 §7.6.5.1), as DER;
    /// `None` where none was handed over.
    #[must_use]
    pub fn own_certificate(&self) -> Option<&[u8]> {
        self.recipient
            .as_ref()
            .map(crate::RecipientSecret::certificate)
    }

    /// The report on `document` by what it is about: the sentences [`crate::Event::Reported`] has, in
    /// their order. `None` until it was made.
    #[must_use]
    pub fn report(&self, document: DocumentId) -> Option<Vec<crate::Told>> {
        let about = self.documents.get(&document)?.about.get()?;
        Some(about.topics.cut(&about.notes))
    }

    /// What reads the comments of the document in front, as it stands now, on a thread of the host's
    /// ([`crate::CommentsReader`]). Nothing is read before the first page is asked of it.
    #[must_use]
    pub fn comments(&self) -> Option<crate::CommentsReader> {
        self.focused().map(crate::CommentsReader::of)
    }

    /// What reads the words of every page of the document in front, as it stands now, on a thread of the
    /// host's ([`crate::WordsReader`]). Nothing is read before the first page is asked of it.
    #[must_use]
    pub fn words(&self) -> Option<crate::WordsReader> {
        self.focused().map(crate::WordsReader::of)
    }

    /// A number that is another one whenever a page of `document` may read otherwise than it did: what a
    /// window compares before it makes a new [`crate::WordsReader`].
    #[must_use]
    pub fn words_count(&self, document: DocumentId) -> u64 {
        self.documents.get(&document).map_or(0, |open| open.ink)
    }

    /// Reads the words looked for as `matching` says, from now on and in every document: on the page
    /// shown ([`crate::Query::Find`]) and through the document ([`crate::Find::Start`]) alike, so that the
    /// two cannot disagree. A search in progress goes on as it was begun.
    pub const fn match_as(&mut self, matching: Matching) {
        self.matching = matching;
    }

    /// What [`Self::match_as`] was last given.
    #[must_use]
    pub const fn matching(&self) -> Matching {
        self.matching
    }

    /// The one page and the range of its readback that are selected in `document`, where something is
    /// and it does not run over a page's end: which of the finds a person is on.
    #[must_use]
    pub fn selected_words(&self, document: DocumentId) -> Option<(usize, (usize, usize))> {
        let (from, to) = self
            .documents
            .get(&document)?
            .selection
            .filter(|chosen| !chosen.empty())?
            .ordered();
        (from.page == to.page).then_some((from.page, (from.offset, to.offset)))
    }

    /// The marks for removal in `document` as they stand: what a window's line says while there are any.
    pub fn marks(&mut self, document: DocumentId) -> crate::Marks {
        self.documents
            .get_mut(&document)
            .map_or_default(Open::marks)
    }

    /// Every page of `document` with a mark for removal on it, those the file brought among them, on the
    /// pages nobody has seen too. It reads each page's list of annotations, so it is asked for once, when
    /// the marks are to be carried out, and never while a page is shown.
    #[must_use]
    pub fn marked_pages(&self, document: DocumentId) -> Vec<crate::MarkedPage> {
        self.documents
            .get(&document)
            .map_or_default(Open::marked_pages)
    }

    /// Everything done to `document`, the newest first: what an undo would take back, what a redo
    /// would do again, and where it was saved. Empty for a document not open and for one nothing was
    /// done to.
    #[must_use]
    pub fn past(&self, document: DocumentId) -> Vec<crate::PastEntry> {
        self.documents.get(&document).map_or_default(Open::past)
    }

    /// The place of the line of [`Self::past`] named `at`, to be read for a small picture of it as it was
    /// right after: asked for a line a person sees, and never for the whole list, since each costs a
    /// replay of what was done. Nothing about the document moves.
    pub fn step_place(&mut self, document: DocumentId, at: crate::Moment) -> crate::StepPlace {
        self.documents
            .get_mut(&document)
            .map_or(crate::StepPlace::Nowhere, |open| {
                crate::StepPlace::of(open, at)
            })
    }

    /// The first page of `document` as its file has it, to be read for a small picture that is kept: without
    /// anything a person typed. Nothing for an encrypted document, and for one that is not open.
    #[must_use]
    pub fn first_page_of(&self, document: DocumentId) -> Option<crate::StepPlaceReader> {
        crate::StepPlaceReader::of_the_first_page(self.documents.get(&document)?)
    }

    /// What `document` calls its pages (ISO 32000-2 §12.4.2), in the order they stand in now, each as
    /// [`crate::Query::PageLabel`] answers it: an empty name where that answers nothing.
    #[must_use]
    pub fn page_names(&self, document: DocumentId) -> Vec<String> {
        self.documents.get(&document).map_or_else(Vec::new, |open| {
            (0..open.page_count)
                .map(|page| open.label(page).unwrap_or_default())
                .collect()
        })
    }

    /// What reads the pages of `document`, as they stand now, for small pictures of them and for what each
    /// of them is ([`crate::PagesReader`]). Nothing is read before the first page is asked of it.
    #[must_use]
    pub fn pages_reader(&self, document: DocumentId) -> Option<crate::PagesReader> {
        self.documents.get(&document).map(crate::PagesReader::of)
    }

    /// A number that is another one whenever [`Self::past`] may answer another list, and 0 while
    /// nothing was done: what a window compares before it asks for the list again.
    #[must_use]
    pub fn past_count(&self, document: DocumentId) -> u64 {
        self.documents.get(&document).map_or(0, Open::past_count)
    }

    /// A number that is another one whenever what `document` says of itself may have changed by an edit,
    /// and 0 while none was made of it: what a window compares before it reads a title again.
    #[must_use]
    pub fn information_count(&self, document: DocumentId) -> u64 {
        self.documents
            .get(&document)
            .map_or(0, Open::information_count)
    }

    /// What [`Command::Undo`] would take back in `document` now, and what [`Command::Redo`] would do
    /// again: the two sentences a window's menu wants without the list ([`Self::past`]).
    #[must_use]
    pub fn undo_and_redo(
        &self,
        document: DocumentId,
    ) -> (Option<crate::Step>, Option<crate::Step>) {
        self.documents.get(&document).map_or_default(Open::steps)
    }

    /// Whether [`Self::facts`] will hold anything, asked before page one is drawn: of what opening the
    /// file read and of its catalog's form, so that a window can keep room for a line.
    #[must_use]
    pub fn may_have_something_to_say(&self, document: DocumentId) -> bool {
        self.documents
            .get(&document)
            .is_some_and(crate::facts::foreseen)
    }

    /// Whether `document` holds a signature, asked before any was checked: the signature fields and
    /// the catalog's `/Perms` are read and nothing is digested.
    #[must_use]
    pub fn holds_a_signature(&self, document: DocumentId) -> bool {
        self.documents.get(&document).is_some_and(Open::is_signed)
    }

    /// Whether the report on `document` was made, its signatures' verdicts among it. One that found
    /// nothing raises no event, so a host that waits for more to say asks this.
    #[must_use]
    pub fn report_is_made(&self, document: DocumentId) -> bool {
        self.documents
            .get(&document)
            .is_some_and(|open| open.about.get().is_some())
    }

    /// [`Self::may_have_something_to_say`] of the document in front, for a thread that opened one and
    /// draws its page one before a window has it.
    #[must_use]
    pub fn front_may_have_something_to_say(&self) -> bool {
        self.focused().is_some_and(crate::facts::foreseen)
    }

    /// What the field of that name holds in the document in front, on whichever page its widgets are:
    /// [`crate::Query::Fields`] answers for the pages shown, and [`crate::Edit::SetField`] sets a field
    /// of any.
    #[must_use]
    pub fn field_holds(
        &self,
        field: &pdf_model::view::QualifiedName,
    ) -> Option<pdf_model::view::ShownValue> {
        let open = self.focused()?;
        open.view.field_value(&open.document, field.clone())
    }

    /// The same of a text note, whose words [`crate::Edit::SetNoteText`] sets on any page.
    #[must_use]
    pub fn note_says(&self, note: pdf_syntax::ObjectId) -> Option<String> {
        let open = self.focused()?;
        pdf_model::popup::note_says(&open.document, &open.view, note)
    }

    /// How many things the pages on the screen are drawn without, and on how many of those pages:
    /// what a window may count as missing from the picture.
    ///
    /// **Not the length of [`crate::Query::Reports`]' lists**, which also carry the repairs: a page whose
    /// ancestry states no `/Resources` (§7.7.3.4) is said to have been read with an empty one, and
    /// every mark it asks for is on it. A window that counted the sentence called a whole page
    /// incomplete (ADR 11118).
    #[must_use]
    pub fn undrawn(&self) -> (usize, usize) {
        let Some(open) = self.focused() else {
            return (0, 0);
        };
        open.on_screen
            .iter()
            .filter_map(|on_screen| on_screen.interpreted.as_ref())
            .map(|interpreted| {
                // not a repair: two counts of this reader's own sentences, the second a part of the
                // first.
                interpreted
                    .reports
                    .len()
                    .saturating_sub(interpreted.repairs)
            })
            .filter(|&items| items > 0)
            .fold((0, 0), |(items, pages), more| {
                (
                    usize::saturating_add(items, more),
                    usize::saturating_add(pages, 1),
                )
            })
    }

    /// The document in front, and the file it is of, where one is open: what a host holds beside a
    /// command that waits, to know when it is carried out whether it still reaches the document it was
    /// given for ([`InFront`]).
    #[must_use]
    pub fn in_front(&self) -> Option<InFront> {
        self.stands_in(self.front_by_name()?)
    }

    /// `document` and the file that stands under its name now, where one is open, in front or behind.
    #[must_use]
    pub fn stands_in(&self, document: DocumentId) -> Option<InFront> {
        Some(InFront {
            document,
            file: TheFile::Read(Arc::clone(&self.documents.get(&document)?.opened)),
        })
    }

    /// The document that was in front as the last one to open took its place: what a host that opened
    /// one behind gives the front back to. It is this viewer's front and not the host's, whose
    /// [`Command::Focus`] for another tab may still wait (ADR 10372).
    #[must_use]
    pub const fn opened_over(&self) -> Option<DocumentId> {
        self.opened_over
    }

    /// The focused document, where one is focused and open.
    pub(crate) fn focused(&self) -> Option<&Open> {
        self.documents.get(&self.focused?)
    }

    /// The focused document, mutably.
    pub(crate) fn focused_mut(&mut self) -> Option<&mut Open> {
        self.documents.get_mut(&self.focused?)
    }
}

/// What a document's restrictions and the reader's level for them make of an operation a window
/// carries out itself ([`Viewer::allowed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Allowed {
    /// Nothing withholds it, or this reader has turned that off.
    Freely,
    /// It is done, and the person is told that the document asks that it is not.
    Warned,
    /// The person is asked before it is done.
    Asked,
    /// It is not done, for these reasons.
    Refused(Vec<String>),
}

/// What the policy said about an edit, with the words a host will need already chosen.
///
/// `Verdict` one crate down, with the sentences attached: the reading is `pdf-model`'s and the
/// wording is this crate's, and the seam between them is here so that `Viewer::edit` matches one
/// value.
#[derive(Debug)]
enum Standing {
    /// Nothing withholds it, or the reader is not obeying.
    Proceed,
    /// The event to send instead of doing anything.
    Refuse(Event),
    /// Do it, then say these.
    Warn(Vec<String>),
    /// Hold it and ask these.
    Ask(Vec<String>),
}

/// [`Command::PlaysHere`]'s and [`Command::ShowsVideoHere`]'s answers as the players §13.2.2's
/// viability is judged for (ADRs 3350, 3538). Video is shown here only by a host that plays sound
/// here too, because a clip's sound goes through the same player.
fn players_of(plays_here: bool, shows_video_here: bool) -> pdf_model::media::Players {
    match (plays_here, shows_video_here) {
        (true, true) => pdf_model::media::Players::AlsoVideoHere,
        (true, false) => pdf_model::media::Players::AlsoHere,
        (false, _) => pdf_model::media::Players::HandOff,
    }
}

#[cfg(test)]
mod kept_tests;

#[cfg(test)]
mod tests {
    use super::{Command, DocumentId, Viewer};

    /// A document of one page and nothing else.
    fn one_page() -> Vec<u8> {
        let objects: [&[u8]; 3] = [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        out
    }

    /// A document of two pages, each a different size and each with a mark on it, so that a turn
    /// moves the target as well as the list.
    fn two_pages() -> Vec<u8> {
        two_pages_with(b"")
    }

    /// [`two_pages`] with `first` written into the first page's dictionary.
    fn two_pages_with(first: &[u8]) -> Vec<u8> {
        let first_page = [
            &b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 5 0 R"[..],
            first,
            b" >>",
        ]
        .concat();
        let objects: [&[u8]; 6] = [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
            &first_page,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 6 0 R >>",
            b"<< /Length 14 >>\nstream\n0 0 50 50 re f\nendstream",
            b"<< /Length 16 >>\nstream\n10 10 80 80 re f\nendstream",
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 7\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        out
    }

    /// A viewer showing page one of [`two_pages`], drawn.
    fn showing_page_one() -> Viewer {
        let mut viewer = Viewer::new(300, 200, 1.0);
        viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: two_pages().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer
    }

    /// The memo's budget reaches the document already open and the one opened after it, and is the
    /// 64 MiB default where no host said otherwise (`doc/questions/A1283`, ADR 4171).
    #[test]
    fn the_memo_budget_reaches_every_open_document_and_every_later_one() {
        let mut viewer = showing_page_one();
        let budget = |viewer: &Viewer, id| viewer.documents[&DocumentId(id)].fonts.memo_budget();
        assert_eq!(budget(&viewer, 1), pdf_model::content::MEMO_BUDGET);
        viewer.handle(Command::MemoBudget(0)).for_each(drop);
        assert_eq!(budget(&viewer, 1), 0);
        viewer
            .handle(Command::Open {
                id: DocumentId(2),
                bytes: two_pages().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        assert_eq!(budget(&viewer, 2), 0);
    }

    /// Two pages, the first drawing a 64 by 64 `DeviceRGB` image the memo keeps, the second blank.
    fn an_image_then_a_blank_page() -> Vec<u8> {
        use std::fmt::Write as _;
        let side = 64_usize;
        let mut samples = String::new();
        for at in 0..side.saturating_mul(side).saturating_mul(3) {
            let _ = write!(samples, "{:02x}", at % 251);
        }
        samples.push('>');
        let content = "q 100 0 0 100 0 0 cm /Im Do Q";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << /XObject << /Im 6 0 R >> >> /Contents 5 0 R >>"
                .to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            format!(
                "<< /Type /XObject /Subtype /Image /Width {side} /Height {side} \
                 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /ASCIIHexDecode \
                 /Length {} >>\nstream\n{samples}\nendstream",
                samples.len()
            ),
        ];
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref = out.len();
        let _ = write!(out, "xref\n0 7\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );
        out.into_bytes()
    }

    /// Review 2470's V11, ADR 9201: the page just left is charged into what the memo leaves of
    /// the host's figure, never beside it, so the two together keep to that one figure. The
    /// budget is chosen, from what page one cost, to hold the memo and less than the page as
    /// well: under it the page left is not kept.
    #[test]
    fn the_page_left_and_the_memo_keep_to_one_budget() {
        let mut viewer = Viewer::new(100, 100, 1.0);
        presenting(
            &mut viewer,
            Command::Open {
                id: DocumentId(1),
                bytes: an_image_then_a_blank_page().into(),
                password: None,
                fragment: None,
            },
        );
        let open = &viewer.documents[&DocumentId(1)];
        let memo = open
            .fonts
            .memo_report()
            .expect("page one's image made the memo")
            .bytes;
        let page = open
            .on_screen
            .iter()
            .find_map(|on_screen| on_screen.interpreted.as_ref())
            .expect("page one is read")
            .bytes;
        assert!(memo > 0 && page > 0, "memo {memo}, page {page}");
        let budget = memo.max(page).saturating_add(memo.min(page) / 2);
        viewer.handle(Command::MemoBudget(budget)).for_each(drop);
        presenting(&mut viewer, Command::GoTo(crate::PageTarget::Next));
        let open = &viewer.documents[&DocumentId(1)];
        let held = open.fonts.memo_report().map_or(0, |report| report.bytes);
        assert!(
            held.saturating_add(open.kept.charge()) <= budget,
            "memo {held} and kept {} over {budget}",
            open.kept.charge()
        );
    }

    /// The scripts' sequence budget reaches the document already open and the one opened after
    /// it, and is the view state's one second where no host said otherwise (ADR 7389).
    #[test]
    fn the_sequence_budget_reaches_every_open_document_and_every_later_one() {
        let mut viewer = showing_page_one();
        let budget = |viewer: &Viewer, id| viewer.documents[&DocumentId(id)].view.sequence_budget();
        assert_eq!(budget(&viewer, 1), pdf_model::view::MAX_SEQUENCE_TIME);
        let stated = std::time::Duration::from_secs(60);
        viewer
            .handle(Command::SequenceBudget(stated))
            .for_each(drop);
        assert_eq!(budget(&viewer, 1), stated);
        viewer
            .handle(Command::Open {
                id: DocumentId(2),
                bytes: two_pages().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        assert_eq!(budget(&viewer, 2), stated);
    }

    /// What a run of events asks to be drawn: page, target and how many commands, in order.
    fn asked(events: &[crate::Event]) -> Vec<(usize, pdf_render::TargetSpec, usize)> {
        events
            .iter()
            .filter_map(|event| match event {
                crate::Event::NeedsRender(request) => {
                    Some((request.page, request.target, request.list.command_count()))
                }
                _ => None,
            })
            .collect()
    }

    /// A turn whose read is left to the host asks for nothing until the host has read the page,
    /// and then asks for exactly what the turn handled whole asks for — the page, its target and
    /// its list — and the target the core foretells is the one it asks at (ADR 1871).
    #[test]
    fn a_turn_read_by_the_host_asks_for_what_a_turn_handled_whole_asks_for() {
        let mut whole = showing_page_one();
        let expected: Vec<crate::Event> = whole
            .handle(Command::GoTo(crate::PageTarget::Next))
            .collect();
        let expected = asked(&expected);
        assert_eq!(expected.len(), 1, "the whole turn asks for page two once");
        assert!(
            expected
                .iter()
                .all(|&(page, _, commands)| page == 1 && commands > 0),
            "and page two's mark is in its list"
        );

        let mut viewer = showing_page_one();
        let unread: Vec<crate::Event> = viewer
            .handle_unread(Command::GoTo(crate::PageTarget::Next))
            .collect();
        assert!(
            asked(&unread).is_empty(),
            "nothing is asked of a page unread"
        );
        let (read, foreseen) = {
            let anticipating = viewer
                .anticipating()
                .expect("the page the turn brought on is handed out unread");
            let foreseen = anticipating.foresee((300, 200), 1.0);
            let parts = pdf_model::progress::Parts::new();
            (anticipating.reader().read(&parts), foreseen)
        };
        let mut events: Vec<crate::Event> = viewer.anticipated(read, None).collect();
        events.extend(viewer.read_the_rest());
        assert_eq!(asked(&events), expected);
        assert_eq!(
            foreseen.map(|foreseen| foreseen.target),
            expected.first().map(|&(_, target, _)| target),
            "the target foretold is the target asked at"
        );
    }

    /// A turn's read handed out to a host's thread leaves the viewer answering meanwhile: a
    /// command handled before the read comes back neither reads the page nor asks for it, and the
    /// read taken in then asks for exactly what the turn handled whole asks for (ADR 2344).
    #[test]
    fn a_read_out_is_left_unread_by_the_commands_handled_while_it_runs() {
        let mut whole = showing_page_one();
        let expected: Vec<crate::Event> = whole
            .handle(Command::GoTo(crate::PageTarget::Next))
            .collect();
        let expected = asked(&expected);

        let mut viewer = showing_page_one();
        viewer
            .handle_unread(Command::GoTo(crate::PageTarget::Next))
            .for_each(drop);
        let read_out = viewer
            .read_out((300, 200), 1.0)
            .expect("the page the turn brought on is handed out");
        assert_eq!(read_out.page(), 1);
        assert_eq!(
            read_out.foreseen().map(|foreseen| foreseen.target),
            expected.first().map(|&(_, target, _)| target),
            "the target foretold is the target asked at"
        );
        let meanwhile: Vec<crate::Event> = viewer.read_the_rest().collect();
        assert!(
            asked(&meanwhile).is_empty(),
            "a settle while the read is out neither reads the page nor asks for it"
        );
        assert!(
            matches!(
                viewer.query(crate::Query::PageGeometry(1)),
                crate::Answer::Geometry(_)
            ),
            "and the page is placed meanwhile, for a window to show what it retains of it"
        );
        let read = std::thread::scope(|scope| {
            scope
                .spawn(|| read_out.read(&pdf_model::progress::Parts::new()))
                .join()
                .expect("the read on its own thread ends")
        });
        let mut events: Vec<crate::Event> = viewer.anticipated(read, None).collect();
        events.extend(viewer.read_the_rest());
        assert_eq!(asked(&events), expected);
    }

    /// A viewer presenting page one of [`two_pages`] with §12.4.4.1's `/Dur` of one second on it.
    fn presenting_a_timed_page() -> Viewer {
        let mut viewer = Viewer::new(300, 200, 1.0);
        viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: two_pages_with(b" /Dur 1").into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer
            .handle(Command::Present(crate::PresentationMode::On))
            .for_each(drop);
        viewer
    }

    /// A read let go before its end brings back a part of a page, which is taken in as nothing at all,
    /// and the page waits for a read as it did (ADR 10620).
    #[test]
    fn a_read_let_go_is_taken_in_as_nothing() {
        let mut viewer = showing_page_one();
        viewer
            .handle_unread(Command::GoTo(crate::PageTarget::Next))
            .for_each(drop);
        let read_out = viewer
            .read_out((300, 200), 1.0)
            .expect("the page the turn brought on is handed out");
        viewer.let_go_of_the_read();
        let read = read_out.read(&pdf_model::progress::Parts::new());
        assert_eq!(viewer.anticipated(read, None).count(), 0);
        assert!(viewer.awaits_a_read(), "the page is to be read whole");
        assert!(viewer.read_out((300, 200), 1.0).is_some());
    }

    /// §12.4.4.1's `/Dur` advance is a page turn inside a `Command::Tick`, and its read is handed
    /// out as an arrow key's is: the tick handled with the read left to the host turns the page,
    /// and the read taken in asks for what the tick handled whole asks for; a tick that turns
    /// nothing hands nothing out and asks for what it asks for whole (ADR 2360).
    #[test]
    fn a_tick_that_advances_the_page_hands_its_read_out() {
        let tick = |millis| Command::Tick { millis };
        let turned = |events: &[crate::Event]| {
            events
                .iter()
                .any(|event| matches!(event, crate::Event::PageChanged { index: 1, .. }))
        };

        let mut whole = presenting_a_timed_page();
        let early: Vec<crate::Event> = whole.handle(tick(400)).collect();
        let expected: Vec<crate::Event> = whole.handle(tick(600)).collect();
        assert!(
            !turned(&early) && turned(&expected),
            "the page turns at its /Dur"
        );
        let expected = asked(&expected);
        assert_eq!(
            expected.iter().map(|&(page, ..)| page).collect::<Vec<_>>(),
            [1]
        );

        let mut viewer = presenting_a_timed_page();
        let mut first: Vec<crate::Event> = viewer.handle_unread(tick(400)).collect();
        assert!(!turned(&first));
        assert!(
            viewer.read_out((300, 200), 1.0).is_none(),
            "a tick that turns nothing brings nothing on to hand out"
        );
        first.extend(viewer.read_the_rest());
        assert_eq!(asked(&first), asked(&early));
        let events: Vec<crate::Event> = viewer.handle_unread(tick(600)).collect();
        assert!(turned(&events));
        let read_out = viewer
            .read_out((300, 200), 1.0)
            .expect("the page the advance brought on is handed out");
        assert_eq!(read_out.page(), 1);
        let read = read_out.read(&pdf_model::progress::Parts::new());
        let mut events: Vec<crate::Event> = viewer.anticipated(read, None).collect();
        events.extend(viewer.read_the_rest());
        assert_eq!(asked(&events), expected);
    }

    /// A document of four pages, each with a mark on it, for Table 29's two-page arrangements.
    fn four_pages() -> Vec<u8> {
        let objects: [&[u8]; 10] = [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Count 4 /Kids [3 0 R 4 0 R 5 0 R 6 0 R] >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 7 0 R >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 8 0 R >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 9 0 R >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 10 0 R >>",
            b"<< /Length 14 >>\nstream\n0 0 50 50 re f\nendstream",
            b"<< /Length 16 >>\nstream\n10 10 80 80 re f\nendstream",
            b"<< /Length 16 >>\nstream\n20 20 60 60 re f\nendstream",
            b"<< /Length 16 >>\nstream\n30 30 40 40 re f\nendstream",
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 11\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 11 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        out
    }

    /// A viewer showing pages one and two of [`four_pages`] side by side, drawn.
    fn showing_a_spread() -> Viewer {
        let mut viewer = Viewer::new(300, 200, 1.0);
        viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: four_pages().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer
            .handle(Command::Layout(
                pdf_model::viewer_preferences::PageLayout::TwoPageLeft,
            ))
            .for_each(drop);
        viewer
    }

    /// A turn of Table 29's two-page arrangement brings two unread pages on, and both leave the
    /// host's thread in one read: the page it stands at first, foretold, and the other after it;
    /// taken in, they ask for exactly what the turn handled whole asks for (ADR 2360). Planted:
    /// with `read_out`'s set-up asked for no other page, it answers `None` here.
    #[test]
    fn a_turn_that_brings_on_two_unread_pages_hands_both_out() {
        let mut whole = showing_a_spread();
        let expected: Vec<crate::Event> = whole
            .handle(Command::GoTo(crate::PageTarget::Index(2)))
            .collect();
        let expected = asked(&expected);
        assert_eq!(
            expected.iter().map(|&(page, ..)| page).collect::<Vec<_>>(),
            [2, 3],
            "the turn brings pages three and four on"
        );

        let mut viewer = showing_a_spread();
        viewer
            .handle_unread(Command::GoTo(crate::PageTarget::Index(2)))
            .for_each(drop);
        let read_out = viewer
            .read_out((300, 200), 1.0)
            .expect("both pages the turn brought on are handed out");
        assert_eq!((read_out.page(), read_out.pages()), (2, 2));
        let meanwhile: Vec<crate::Event> = viewer.read_the_rest().collect();
        assert!(
            asked(&meanwhile).is_empty(),
            "a settle while the read is out reads neither page"
        );
        for page in [2, 3] {
            assert!(
                matches!(
                    viewer.query(crate::Query::PageGeometry(page)),
                    crate::Answer::Geometry(_)
                ),
                "page {page} is placed meanwhile"
            );
        }
        let read = std::thread::scope(|scope| {
            scope
                .spawn(|| read_out.read(&pdf_model::progress::Parts::new()))
                .join()
                .expect("the read on its own thread ends")
        });
        let mut events: Vec<crate::Event> = viewer.anticipated(read, None).collect();
        events.extend(viewer.read_the_rest());
        assert_eq!(asked(&events), expected);
    }

    /// A viewer showing page one of [`four_pages`] in Table 29's `OneColumn`, drawn.
    fn showing_a_column() -> Viewer {
        let mut viewer = Viewer::new(300, 200, 1.0);
        viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: four_pages().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer
            .handle(Command::Layout(
                pdf_model::viewer_preferences::PageLayout::OneColumn,
            ))
            .for_each(drop);
        viewer
    }

    /// A scroll, a zoom or a resize with a number that is not finite leaves the view finite and
    /// where it was, whichever host sent it (review 2501-I10, ADR 9053).
    #[test]
    fn a_number_that_is_not_finite_leaves_the_view_finite() {
        let mut viewer = showing_a_column();
        let view = |viewer: &Viewer| match viewer.query(crate::Query::View) {
            crate::Answer::View(view) => view,
            other => panic!("an open document answers its view: {other:?}"),
        };
        viewer
            .handle(Command::Scroll { dx: 0.0, dy: 50.0 })
            .for_each(drop);
        let before = view(&viewer);
        for command in [
            Command::Scroll {
                dx: f32::NAN,
                dy: 0.0,
            },
            Command::Scroll {
                dx: 0.0,
                dy: f32::INFINITY,
            },
            Command::Zoom {
                zoom: crate::command::Zoom::Scale(f32::NAN),
                at: None,
            },
            Command::Zoom {
                zoom: crate::command::Zoom::In,
                at: Some((f32::NAN, 0.0)),
            },
            Command::Resize {
                width: 300,
                height: 200,
                scale: f32::INFINITY,
            },
        ] {
            viewer.handle(command).for_each(drop);
            let after = view(&viewer);
            assert!(
                after.scroll.0.is_finite() && after.scroll.1.is_finite(),
                "{after:?}"
            );
        }
        assert!(
            before.scroll.1 > 0.0,
            "the finite scroll moved the view: {before:?}"
        );
    }

    /// Review 2394's U04: a scroll of Table 29's `OneColumn` that uncovers an unread page beside
    /// the read one the view stands at hands that page's read out, as a turn's is, and taken in
    /// it asks for exactly what the scroll handled whole asks for (ADR 8365). Planted: with
    /// `set_up_the_read` answering `None` for a page that stands interpreted, nothing is handed
    /// out here.
    #[test]
    fn a_scroll_that_uncovers_an_unread_page_hands_its_read_out() {
        let scroll = || Command::Scroll { dx: 0.0, dy: 150.0 };
        let mut whole = showing_a_column();
        let expected: Vec<crate::Event> = whole.handle(scroll()).collect();
        let expected = asked(&expected);
        let uncovered: Vec<usize> = expected.iter().map(|&(page, ..)| page).collect();
        assert!(
            !uncovered.is_empty() && !uncovered.contains(&0),
            "the scroll uncovers a page after the first, which stays read: {uncovered:?}"
        );

        let mut viewer = showing_a_column();
        let unread: Vec<crate::Event> = viewer.handle_unread(scroll()).collect();
        assert!(
            asked(&unread).is_empty(),
            "nothing is asked of a page unread"
        );
        let read_out = viewer
            .read_out((300, 200), 1.0)
            .expect("the page the scroll uncovered is handed out");
        assert_eq!(
            (read_out.page(), read_out.pages()),
            (uncovered[0], uncovered.len())
        );
        let read = std::thread::scope(|scope| {
            scope
                .spawn(|| read_out.read(&pdf_model::progress::Parts::new()))
                .join()
                .expect("the read on its own thread ends")
        });
        let mut events: Vec<crate::Event> = viewer.anticipated(read, None).collect();
        events.extend(viewer.read_the_rest());
        assert_eq!(asked(&events), expected);
    }

    /// A read out that comes back to a view changed while it ran is shown as it was read, under the
    /// ink it was read under, and the page is handed out once more and then asked for under the view
    /// as it stands (ADR 10181). Planted: with the reading installed as the present one, nothing is
    /// handed out a second time; with it dropped, nothing is asked for after the first read.
    #[test]
    fn a_read_out_under_a_view_changed_since_is_shown_and_the_page_read_again() {
        let inks = |events: &[crate::Event]| -> Vec<(usize, u64)> {
            events
                .iter()
                .filter_map(|event| match event {
                    crate::Event::NeedsRender(request) => Some((request.page, request.ink)),
                    _ => None,
                })
                .collect()
        };
        let mut viewer = showing_page_one();
        viewer
            .handle_unread(Command::GoTo(crate::PageTarget::Next))
            .for_each(drop);
        let first = viewer
            .read_out((300, 200), 1.0)
            .expect("the page the turn brought on is handed out")
            .read(&pdf_model::progress::Parts::new());
        let ink = |viewer: &Viewer| {
            viewer
                .documents
                .get(&DocumentId(1))
                .expect("the document is open")
                .ink
        };
        let read_under = ink(&viewer);
        viewer
            .handle(Command::Delegate(
                pdf_model::view::WidgetAppearances::Delegated,
            ))
            .for_each(drop);
        let now = ink(&viewer);
        assert_ne!(read_under, now, "the command changed the ink");

        let mut events: Vec<crate::Event> = viewer.anticipated(first, None).collect();
        assert!(viewer.is_behind(1) && viewer.awaits_a_read());
        let second = viewer
            .read_out((300, 200), 1.0)
            .expect("a page behind is handed out once more");
        assert_eq!((second.page(), second.pages()), (1, 1));
        events.extend(viewer.read_the_rest());
        assert_eq!(
            inks(&events),
            [(1, read_under)],
            "page two is shown as it was read"
        );

        let second = second.read(&pdf_model::progress::Parts::new());
        let mut events: Vec<crate::Event> = viewer.anticipated(second, None).collect();
        events.extend(viewer.read_the_rest());
        assert_eq!(inks(&events), [(1, now)], "and then as it stands");
        assert!(!viewer.is_behind(1) && !viewer.awaits_a_read());
    }

    /// A page interpreted ahead under a host's delegated widgets is the page the first `Resize`
    /// draws, not one it interprets again (ADR 1539).
    ///
    /// **Written against the defect**: `anticipate` interpreted under the view's own default, the
    /// first `settle` then applied `Command::Delegate`'s answer, found it changed and dropped the
    /// interpretation — so `quorra-gtk` and `quorra-qt`, which delegate, interpreted page one twice.
    /// The revision is what counts interpretations.
    #[test]
    fn a_delegating_host_keeps_the_page_it_interpreted_ahead() {
        let mut viewer = Viewer::new(0, 0, 1.0);
        for command in [
            Command::Delegate(pdf_model::view::WidgetAppearances::Delegated),
            Command::Open {
                id: DocumentId(1),
                bytes: one_page().into(),
                password: None,
                fragment: None,
            },
        ] {
            viewer.handle(command).for_each(drop);
        }
        viewer.anticipate().for_each(drop);
        let revision = |viewer: &Viewer| {
            viewer
                .documents
                .get(&DocumentId(1))
                .map(|open| open.revision)
        };
        let ahead = revision(&viewer);
        viewer
            .handle(Command::Resize {
                width: 100,
                height: 100,
                scale: 1.0,
            })
            .for_each(drop);
        assert_eq!(
            revision(&viewer),
            ahead,
            "the first resize interpreted nothing the anticipation had not"
        );
        assert!(
            ahead.is_some_and(|revision| revision > 0),
            "the page was interpreted ahead"
        );
    }

    /// Every document a host names gets this reader's answers, the second as well as the first.
    ///
    /// **Written against the defect `Open::around` had**, which lost §8.10.4's target documents,
    /// §8.11.4.4's audience, Table 166's clock, §10.8.3's simulation and §12.4.4's presentation on
    /// the action path (ADR 1263). A window now opens a second document by name — a second path on
    /// its command line, a file a person chose — and each of those values is documented as
    /// applying "to every one opened afterwards", so a document opened *after* the answers were
    /// given is the case this asserts, beside the first.
    #[test]
    fn a_second_document_a_host_names_gets_every_answer_the_first_did() {
        let mut viewer = Viewer::new(100, 100, 1.0);
        let audience = pdf_model::optional_content::Audience {
            language: Some("de".to_owned()),
            ..pdf_model::optional_content::Audience::NONE
        };
        let clock = pdf_syntax::Date::parse("D:20260922120000Z");
        assert!(clock.is_some(), "a §7.9.4 date this test can write");
        for command in [
            Command::Audience(audience.clone()),
            Command::Clock(clock),
            Command::Author(Some("Ada Reader".to_owned())),
            Command::TypingLanguage(
                pdf_model::view::LanguageTag::stated("de-AT").expect("a language tag"),
            ),
            Command::Separations(true),
            Command::Guidelines(true),
            Command::NullFontSubstitute(true),
            Command::Present(crate::PresentationMode::On),
        ] {
            viewer.handle(command).for_each(drop);
        }
        for id in [DocumentId(1), DocumentId(2)] {
            viewer
                .handle(Command::Open {
                    id,
                    bytes: one_page().into(),
                    password: None,
                    fragment: None,
                })
                .for_each(drop);
        }
        for id in [DocumentId(1), DocumentId(2)] {
            let Some(open) = viewer.documents.get(&id) else {
                panic!("{id:?} did not open");
            };
            assert!(
                std::sync::Arc::ptr_eq(&open.references, &viewer.references),
                "{id:?}: §8.10.4's supply is the reader's"
            );
            assert_eq!(open.view.audience(), &audience, "{id:?}: §8.11.4.4");
            assert_eq!(open.view.modification_time(), clock, "{id:?}: Table 166");
            assert_eq!(
                open.view.annotation_author(),
                Some("Ada Reader"),
                "{id:?}: Table 172"
            );
            assert_eq!(
                open.view.typing_language(),
                Some("de-AT"),
                "{id:?}: ISO 14289-1 section 7.2"
            );
            assert!(open.view.separation_simulation(), "{id:?}: §10.8.3");
            assert!(open.view.guidelines(), "{id:?}: §14.11.2.2");
            assert!(open.view.null_font_substitute(), "{id:?}: §9.3.1, A738");
        }
        assert_eq!(
            viewer.focused,
            Some(DocumentId(2)),
            "the document named last is the one in front, which a host's tab strip follows"
        );
    }

    /// A server's answer to a submission says it is one, and §12.7.6.4's import keeps its word.
    ///
    /// Table 246's `/Status` is "[a] status string that shall be displayed indicating the result
    /// of an action, typically a submit-form action", so the sentence in front of it names the
    /// action whose result it is. The two routes share one import (§12.7.6.2's "incorporating it
    /// into the interactive form"), and what differs is only the word a person reads.
    #[test]
    fn an_answer_to_a_submission_is_worded_as_one_and_an_import_as_an_import() {
        let fdf: &[u8] = b"%FDF-1.2\n1 0 obj\n<< /FDF << /Status (Thank you) /Fields \
            [ << /T (Text1) /V (Ada) >> ] >> >>\nendobj\n\
            trailer\n<< /Root 1 0 R >>\n%%EOF\n";
        let notes = |events: Vec<crate::Event>| -> Vec<String> {
            events
                .into_iter()
                .filter_map(|event| match event {
                    crate::Event::Reported { notes, .. } => Some(notes),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let mut viewer = Viewer::new(100, 100, 1.0);
        viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: one_page().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);

        let answered = notes(
            viewer
                .handle(Command::Respond {
                    document: DocumentId(1),
                    answers: crate::Answered::Submission,
                    source: "http://127.0.0.1/submit".to_owned(),
                    format: pdf_model::action::DataFormat::Fdf,
                    bytes: fdf.to_vec(),
                })
                .collect(),
        );
        assert!(
            answered.contains(&"submit-form answer: status — Thank you".to_owned()),
            "{answered:?}"
        );
        assert!(
            answered.contains(
                &"submit-form answer: 1 field(s) imported from http://127.0.0.1/submit, into 0 \
                  widget(s)"
                    .to_owned()
            ),
            "{answered:?}"
        );
        assert!(
            answered.iter().all(|note| !note.starts_with("import-data")),
            "no sentence about a submission's answer calls it an import-data action: {answered:?}"
        );

        // The same bytes by §12.7.6.4's route: the action named the file and the host supplied it.
        let Some(open) = viewer.documents.get_mut(&DocumentId(1)) else {
            panic!("the document opened");
        };
        open.awaited.push(crate::awaited::Requested::Import(
            pdf_model::action::ImportData {
                file: "answers.fdf".to_owned(),
                format: pdf_model::action::DataFormat::Fdf,
            },
        ));
        let imported = notes(
            viewer
                .handle(Command::Supply {
                    purpose: crate::Purpose::ImportData,
                    bytes: Some(fdf.to_vec()),
                })
                .collect(),
        );
        assert!(
            imported.contains(&"import-data: status — Thank you".to_owned()),
            "{imported:?}"
        );
        assert!(
            imported
                .contains(&"import-data: 1 field(s) from answers.fdf, into 0 widget(s)".to_owned()),
            "{imported:?}"
        );
    }

    /// A page drawn for a tab behind the front is that tab's answer, and it is kept.
    ///
    /// The shape a window's command line makes: the second document opens and asks for its first
    /// page, the first is given the front back, and the drawing lands afterwards. Looked up in the
    /// focused document alone, the answer was dropped and the second tab never drew (ADR 1275).
    #[test]
    fn an_answer_for_a_document_behind_the_front_is_kept() {
        let mut viewer = Viewer::new(100, 100, 1.0);
        let mut asked = None;
        for id in [DocumentId(1), DocumentId(2)] {
            let events: Vec<crate::Event> = viewer
                .handle(Command::Open {
                    id,
                    bytes: one_page().into(),
                    password: None,
                    fragment: None,
                })
                .collect();
            asked = events.into_iter().find_map(|event| match event {
                crate::Event::NeedsRender(request) if request.document == id => Some(request.token),
                _ => None,
            });
        }
        let Some(token) = asked else {
            panic!("the second document asked for its first page");
        };
        viewer.handle(Command::Focus(DocumentId(1))).for_each(drop);
        let events: Vec<crate::Event> = viewer
            .handle(Command::RenderReady {
                token,
                rendered: crate::Rendered::Presented,
            })
            .collect();
        assert!(
            events.is_empty(),
            "nothing is damaged in the front for a page of the tab behind it: {events:?}"
        );
        let behind = &viewer.documents[&DocumentId(2)].on_screen;
        assert!(
            behind
                .iter()
                .all(|page| page.pending.is_none() && page.shown.is_some()),
            "the second document's page is recorded as drawn rather than still outstanding"
        );
    }

    /// One tagged page carrying a `NoZoom` annotation, whose one marked-content sequence shows
    /// `X` and whose structure element says, by §14.9.4's `/ActualText`, that it reads as `Y`.
    ///
    /// The two halves are the two things ADR 5205 keeps apart: Table 167's `NoZoom` (`/F 12` is
    /// Print and `NoZoom`) makes §12.5.3 re-place the annotation on every change of magnification,
    /// and the structure element is what a reading for marks leaves unread (ADR 3285).
    fn tagged_with_a_no_zoom_annotation() -> Vec<u8> {
        let content = "/Span <</MCID 0>> BDC BT /F1 12 Tf 10 50 Td (X) Tj ET EMC\n";
        let appearance = "0 0 0 rg 0 0 30 30 re f\n";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
                .to_owned(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 /Annots [9 0 R] >>"
                .to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}endstream",
                content.len()
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree 8 0 R /ParentTreeNextKey 1 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Span /P 6 0 R /Pg 3 0 R /K [0] /ActualText (Y) >>".to_owned(),
            "<< /Nums [0 [7 0 R]] >>".to_owned(),
            "<< /Type /Annot /Subtype /Square /Rect [40 40 70 70] /F 12 /AP << /N 10 0 R >> >>"
                .to_owned(),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 30 30] /Length {} >>\n\
                 stream\n{appearance}endstream",
                appearance.len()
            ),
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(
                format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = out.len();
        let size = objects.len().saturating_add(1);
        out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        out
    }

    /// Handles `command` as a host drawing on its own surface does: every render it asks for is
    /// answered at once, so that a render asked for afterwards was asked for by the command.
    fn presenting(viewer: &mut Viewer, command: Command) -> Vec<crate::Event> {
        let events: Vec<crate::Event> = viewer.handle(command).collect();
        for event in &events {
            if let crate::Event::NeedsRender(request) = event {
                viewer
                    .handle(Command::RenderReady {
                        token: request.token,
                        rendered: crate::Rendered::Presented,
                    })
                    .for_each(drop);
            }
        }
        events
    }

    /// A viewer showing [`tagged_with_a_no_zoom_annotation`], read and drawn.
    fn showing_a_tagged_no_zoom_page() -> Viewer {
        let mut viewer = Viewer::new(300, 400, 1.0);
        presenting(
            &mut viewer,
            Command::Open {
                id: DocumentId(1),
                bytes: tagged_with_a_no_zoom_annotation().into(),
                password: None,
                fragment: None,
            },
        );
        viewer
    }

    /// A wheel notch over a tagged page with a `NoZoom` annotation re-places the annotation rather
    /// than reading the page again, and what the page reads back is still the structure's.
    ///
    /// §12.5.3 makes the annotation's placement a function of the magnification, and ADR 0777
    /// made the notch a re-run of the annotation pass over the content half the first reading
    /// kept. A page's first reading is made for its marks and leaves §14.9's structure unread
    /// (ADR 3285), and the replacement such a reading made was being thrown away — so on a tagged
    /// document every notch read the whole page again: on ISO 32000-2's own file, page 407's
    /// notch was 2.95 ms where ADR 0777 had left it at 402 µs (ADR 5205). The replacement is
    /// what this asserts is kept, and the readback is what keeping it must not cost: `Y`, as
    /// §14.9.4's `/ActualText` says, from the drawing path and from a whole reading alike.
    #[test]
    fn a_notch_over_a_tagged_no_zoom_page_re_places_and_reads_back_the_structure() {
        let mut viewer = showing_a_tagged_no_zoom_page();
        let held = |viewer: &Viewer| {
            let open = &viewer.documents[&DocumentId(1)];
            let on_screen = open.on(0).expect("the page is on the screen");
            let list = on_screen
                .interpreted
                .as_ref()
                .map(|interpreted| std::sync::Arc::clone(&interpreted.list))
                .expect("the page is read");
            let deferred = on_screen.replaceable.as_ref().map(|kept| kept.deferred);
            (list, deferred)
        };
        let (before, kept) = held(&viewer);
        assert_eq!(
            kept,
            Some(true),
            "the first reading, made for its marks, keeps the replacement it made"
        );

        presenting(
            &mut viewer,
            Command::Zoom {
                zoom: crate::Zoom::In,
                at: None,
            },
        );
        let (after, kept) = held(&viewer);
        assert!(
            !std::sync::Arc::ptr_eq(&before, &after),
            "§12.5.3 moves the annotation, so the notch makes a new list"
        );
        assert_eq!(kept, Some(true), "and the replacement survives the notch");

        let open = &viewer.documents[&DocumentId(1)];
        let drawn = open.readback(0).map(|readback| readback.text.clone());
        assert_eq!(drawn.as_deref().map(str::trim), Some("Y"));
        let whole = crate::open::interpret(open, 0).expect("the page reads");
        assert!(
            !whole.interpretation.structure_deferred,
            "a whole reading is not made from a replacement that deferred the structure"
        );
        assert_eq!(whole.interpretation.text.trim(), "Y");
    }

    /// A wheel tick over a view that does not change interprets nothing, even on the one kind of
    /// page a change of magnification does interpret (`doc/todo/46`).
    ///
    /// Three ticks a person makes that change no view: a scroll against the top of the document,
    /// a scroll of nothing, and a zoom notch pressed against the magnification's bound. Each is
    /// the same list and the same revision afterwards, and asks for no render.
    #[test]
    fn a_wheel_tick_over_an_unchanged_view_interprets_nothing() {
        let mut viewer = showing_a_tagged_no_zoom_page();
        // Past the bound from any fit: `Open::stepped` clamps, so the last of these change nothing
        // and the ones after the loop are the ticks under test.
        for _ in 0..64 {
            presenting(
                &mut viewer,
                Command::Zoom {
                    zoom: crate::Zoom::Out,
                    at: None,
                },
            );
        }
        let state = |viewer: &Viewer| {
            let on_screen = viewer.documents[&DocumentId(1)]
                .on(0)
                .expect("the page is on the screen");
            let list = on_screen
                .interpreted
                .as_ref()
                .map(|interpreted| std::sync::Arc::clone(&interpreted.list))
                .expect("the page is read");
            (list, on_screen.revision)
        };
        let ticks = [
            Command::Scroll { dx: 0.0, dy: -48.0 },
            Command::Scroll { dx: 0.0, dy: 0.0 },
            Command::Zoom {
                zoom: crate::Zoom::Out,
                at: None,
            },
        ];
        for tick in ticks {
            let (list, revision) = state(&viewer);
            let described = format!("{tick:?}");
            let events = presenting(&mut viewer, tick);
            let (after, revised) = state(&viewer);
            assert!(
                std::sync::Arc::ptr_eq(&list, &after) && revision == revised,
                "{described} read the page again"
            );
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, crate::Event::NeedsRender(_))),
                "{described} asked for a render"
            );
        }
    }
}
