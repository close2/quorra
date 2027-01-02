//! `viewer-core`'s vocabulary, spelled in C.
//!
//! The third host on `doc/ui-boundary.md`'s boundary and the last one `doc/todo/30` names, after
//! GTK4 (ADR 0244) and Qt 6 (ADR 0246). Its whole subject is the one thing those two did not
//! have to face: **a C caller cannot fail to compile.** Every guarantee this project gets from
//! leaving `viewer-core`'s enums exhaustive — *"a new `Event` should fail to compile in every
//! consumer"* — is unavailable here, and what replaces it has to be said rather than assumed.
//!
//! ADR 0247 is the argument. What follows is the shape, and the four questions it answers.
//!
//! # 1. Commands are functions, not a tagged union
//!
//! `quorra_open`, `quorra_go_to_page`, `quorra_zoom`: one entry point per [`viewer_core::Command`],
//! taking that command's own arguments. The alternative — one `quorra_command` struct with a tag
//! and a union — was refused for a reason that is entirely about C: **a union's size is part of
//! the ABI**, so a command added later changes the size of a type every caller has already
//! compiled, and an old caller passing an old-sized struct to a new library is undefined
//! behaviour that no diagnostic catches. A function added later is a symbol an old caller never
//! looks up. A caller compiled against version 1 keeps working against version 2 with no source
//! change and no recompilation; what it loses is the new command, which is what "an old program
//! does not use a new feature" should cost.
//!
//! # 2. Events and answers arrive owned, in a batch the caller frees
//!
//! [`Viewer::handle`](viewer_core::Viewer::handle) returns an iterator borrowing the viewer, and
//! [`Viewer::query`](viewer_core::Viewer::query) an [`Answer`](viewer_core::Answer) that may too.
//! Neither survives a C boundary: a caller holding a borrow and calling back into the viewer is
//! the aliasing bug `viewer-qt` needed a `Busy` guard for (ADR 0246, section 3), and here nothing at all
//! would say so.
//!
//! So a command returns a `quorra_events *` — an owned batch, read with indexed accessors and
//! released with `quorra_events_free`. **The viewer's borrow ends before the caller sees anything**,
//! which is what makes re-entrancy a non-question rather than a rule. The same shape carries a
//! structured answer: `quorra_outline` is owned, and it is owned *cheaply* because ADR 0247's second
//! amendment made [`Answer::Outline`](viewer_core::Answer::Outline) owned on the Rust side too.
//!
//! **A callback was the other candidate and is refused.** A `void (*)(const quorra_event *, void *)`
//! saves an allocation and buys the caller a chance to call `quorra_go_to_page` from inside the
//! dispatch of the events `quorra_open` produced — which on the Rust side is `&mut Viewer` held
//! twice.
//!
//! # 3. A raster goes back through the request that asked for it
//!
//! [`Event::NeedsRender`](viewer_core::Event::NeedsRender) carries an `Arc<DisplayList>`, and a
//! display list is not a thing to put in a header: it is clause 8 and clause 9 in a data
//! structure, and a C caller has no use for it that is not "draw this", which is what the request
//! already means. So the request crosses as an **opaque handle** the caller may move to another
//! thread, and `quorra_render_request_rasterise` draws it with `render-cpu` — this crate holds a
//! rasteriser for exactly that reason and for no other.
//!
//! The round trip is kept as a round trip rather than hidden inside `quorra_open`, because the
//! whole point of `NeedsRender`/`RenderReady` is that the *host* decides where the work runs. A C
//! caller that wants the page drawn on a worker thread has the same lever `viewer-ui` has.
//!
//! `quorra_render_ready_raster` takes the request back beside the raster, which is how the token
//! returns without being in the header at all: `RenderToken` is opaque in Rust and stays opaque
//! here.
//!
//! Pixels reach the caller by **copy into a buffer the caller owns** (`quorra_frame_copy`). No
//! pointer into the viewer's memory is ever handed out, so there is no lifetime for a C program
//! to get wrong, and the cost is the one copy `doc/ui-boundary.md` prices tier 1 at — the same
//! copy `gdk::MemoryTexture` and `QImage` make, measured on both at 11.5 and 12.0 GB/s.
//!
//! # 4. A variant added later, and what it costs a compiled C caller
//!
//! This is the question the other two hosts never had to answer, and the honest answer has three
//! parts.
//!
//! **An event kind is a `uint32_t` a caller switches on**, and a kind it does not know cannot be
//! made to fail its build. So every event also answers `quorra_events_describe` — one sentence,
//! for *every* kind including ones the caller has never heard of — so that an unknown event can
//! be logged rather than dropped in silence. That is trap 5 translated: the loud failure this
//! project prefers, in the only form C leaves available.
//!
//! **And the count is checkable at startup.** The header states `QUORRA_EVENT_KIND_COUNT` as it was
//! when the caller was compiled; the library answers `quorra_event_kind_count()` with what it has.
//! `quorra_abi_check` compares them and the version, and a caller that runs it in `main` has
//! converted "fails to compile in every consumer" into "**fails to start, once, saying which
//! number moved**". It is weaker — it is a runtime check rather than a build failure, and a
//! caller may decline to make it — and it is the strongest thing available.
//!
//! **What it costs, stated plainly.** A new `Event` costs a compiled C caller *nothing* until it
//! meets one, and then costs it a `default:` arm that says what it does not understand. A new
//! `Command` costs it nothing. A changed *shape* — the kind of change ADR 0167 and ADR 0247 both
//! made, where a variant gains a field — costs it a new accessor function and leaves the old one
//! answering what it always answered. And a change to a **struct passed by value**, of which this
//! header has three (`quorra_geometry`, `quorra_frame`, `quorra_viewing`), costs it a recompilation
//! it has no way of knowing it needs — which is why they are few and small, and are the boundary's
//! most expensive kind of change. `quorra_abi_version` is what a caller checks before believing any
//! of them.
//!
//! **And a change to a variant's *shape* that this ABI does not expose costs it nothing at all.**
//! `viewer_core::Edit::SetField`'s value is a [`viewer_core::Entered`] rather than one string, so
//! that §12.7.5.4's list box can say which of Table 234's options are selected (ADR 0248) — a
//! change every Rust consumer had to compile against and this crate did not, because its entry
//! points did not expose that shape. `QUORRA_EVENT_KIND_COUNT` is the number a C caller's
//! `quorra_abi_check` compares, and the reason it is a *number* rather than a promise: a change
//! that moves it has the caller say so at startup.
//!
//! **A new event *kind* moves it**, which is the other half: `viewer_core::Event::Searched` is one,
//! so an old caller's `quorra_abi_check` refuses at startup rather than dropping a message it has
//! no arm for. Three entry points came with it — `quorra_find_start`, `quorra_find_continue`,
//! `quorra_find_stop` — and one accessor, `quorra_event_searched` (ADR 0250).
//!
//! # Errors, because a C caller cannot see a `Result`
//!
//! Every fallible entry point returns [`Status`] as an `int32_t`, and every out-parameter is
//! written only on `QUORRA_OK`. `quorra_status_message` turns one into a sentence. Nothing here
//! returns a sentinel value that has to be told apart from data, and nothing swallows a refusal:
//! a document that will not open is `Event::OpenFailed` carrying the reason `pdf-syntax` gave,
//! which is a *fact about the file* and reaches the caller through the same channel every other
//! fact does.
//!
//! # Where the `unsafe` is
//!
//! One module, [`abi`], and `tests/unsafe_position.rs` counts its tokens and asserts that
//! everything else in the crate is safe Rust. `doc/todo/30` reserved the permission for this
//! crate; `viewer-qt` took one token of it a round early with a test on its position (ADR 0246),
//! and this crate follows that precedent rather than inventing a second.
//!
//! Every entry point does the same three things and nothing else: turn raw arguments into safe
//! Rust values, call a safe function in one of the modules below, and write the result through
//! an out-parameter. **There is no PDF parsing behind an `unsafe`**: every crate that touches a
//! document's bytes keeps `#![forbid(unsafe_code)]`, unchanged, and this crate touches messages.

#![deny(unsafe_code)]

// The only place in this crate the permission is used, and `tests/unsafe_position.rs` is what
// keeps that true. Everything it calls is safe Rust in the modules beside it.
#[expect(unsafe_code)]
pub mod abi;

pub mod answers;
mod commands;
mod confining;
mod events;
pub mod form;
mod keyboard;
mod kinds;
mod menu;
mod panels;
mod printing;
mod reads;
mod ribbon;
/// A test's own directory, gone when the test ends (one helper for every crate's tests).
#[cfg(test)]
#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
mod session;
mod settings;
mod shapes;
mod start;
mod status;
mod tabs;
mod tools;
mod window;

pub use answers::{
    Collection, ColumnFacts, Matches, Miniature, NodeFacts, NodeStyle, ObjectRef, Popups, Structure,
};
pub use commands::{CommandsTextKind, FoundCommands};
pub use confining::workers_in;
pub use events::{Events, ScriptQuestionNumbers, Searched, TransitionNumbers};
pub use form::Form;
pub use keyboard::{ActKind, KeyKind};
pub use kinds::{
    AcceptKind, AlertButtonKind, AlertButtonsKind, AlertIconKind, AlignmentKind, AnsweredKind,
    AttachKind, BoundaryKind, BoxKind, CollectionViewKind, ColumnKind, ColumnTextKind, ControlKind,
    DataFormatKind, DecorationKind, DelegateKind, DirectionKind, DuplexKind, ElementKind,
    EventKind, FocusKind, FolderTextKind, InitialKind, LayoutKind, LevelKind, MarkupKind,
    MeasurePart, MethodKind, NavigatorKind, NoteKind, OrderKind, OversizeKind, PageModeKind,
    PageTargetKind, PixelFormat, PointerKind, PolicyKind, PositionKind, PreferenceKey, PresentKind,
    PrintHeldKind, PrintHoldKind, PrintScalingKind, PurposeKind, QuestionLabelKind, ReaderKind,
    RestrictKind, RestrictedKind, RowKind, ScopeKind, ScriptAnswerKind, ScriptQuestionKind,
    ScriptTextKind, ScriptsKind, SelectKind, ShortfallKind, TextKind, ZoomKind,
};
pub use menu::{MenuFlags, MenuTextKind};
pub use panels::{Outline, OutlineStyle, Panel, StandsKind};
pub use printing::{PrintFindingKind, PrintLosses};
pub use reads::Reads;
pub use ribbon::{ReachKind, RibbonKind, RibbonState, RibbonStep, RibbonTextKind, ShapeKind};
pub use session::{
    FrameInfo, Session, clock_date, data_format_of_media_type, rasterise, rasterise_window,
    window_for,
};
pub use settings::Stated;
pub use shapes::Quads;
pub use start::{StartTextKind, Starting};
pub use status::Status;
pub use tabs::{TABS, number as number_of_a_tab};
pub use tools::{FieldTextKind, PlaceKind, ToolsKind, ToolsTextKind, WindowTools};
pub use window::{
    Accessible, AccessibleActKind, AccessibleElement, AccessibleTextKind, AccessibleUnitKind,
    AskedKind, AskedList, BarKind, BoxButtonKind, BoxTextKind, CameKind, Chosen, Comment,
    CommentAct, CommentActKind, CommentTextKind, Comments, CommentsTextKind, ErrandTextKind,
    FindBarTextKind, FindTextKind, Finds, FindsTextKind, FoundRow, HAND_GOES_ON, HAND_SENDS,
    HAND_SHOWS, ListTextKind, Listed, ListedKind, MessageKind, MessageTextKind, NoteBox,
    NoticeTextKind, Notices, OwedKind, Owing, PictureInfo, PrintDocument, PrintWishes, Repainted,
    Run, Said, Signatures, SignaturesLine, SignaturesLineKind, SignaturesTextKind, Smaller,
    SmallerRow, SmallerTextKind, WheelKind, Window, WindowChrome, WindowExtents, WindowPlacement,
    WorkKind, pages_named,
};
