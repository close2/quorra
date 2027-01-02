//! The numbers a C caller switches on, and the names it prints for a number it does not know.
//!
//! **This module is where `viewer-core`'s "nothing is `#[non_exhaustive]`" rule is translated
//! into the only thing C offers.** On the Rust side a new [`viewer_core::Event`] fails to compile
//! in every consumer; here it becomes a `uint32_t` an old caller has no arm for. Three things
//! make that survivable, and all three live here: every kind has a **name**, every kind has a
//! **count** a caller can check against its header at startup, and the `match` in
//! [`EventKind::of`] is exhaustive over `viewer_core::Event`, so a variant added to that crate
//! fails to compile *in this file* and cannot reach a caller unnamed.

//! # Two kinds of enumeration, and only one of them is counted
//!
//! An enumeration this ABI **takes** — [`PageTargetKind`], [`ZoomKind`], [`PointerKind`] — refuses
//! a number it does not define, with [`crate::Status::WrongKind`]. Nothing else is possible: a
//! caller has asked for something this build has no meaning for.
//!
//! An enumeration this ABI **answers with** — [`EventKind`], [`ControlKind`], [`RowKind`],
//! [`PixelFormat`] — cannot refuse, because the number is already in the caller's hands. Each is
//! produced by a `match` that is exhaustive over the Rust type behind it, so a variant added to
//! `viewer-core`, `pdf-model` or `viewer-host` fails to compile *here*, which is the last place a
//! compiler can still say so; and each has a `from_code`, so a caller that meets a number this
//! build does not define learns that it does not rather than switching on it by accident.
//!
//! **Only [`EventKind`] has a count in `quorra_abi_check`, and that is deliberate rather than an
//! omission.** An event *arrives*: a caller receives one whether or not it asked, so a kind added
//! later is met by a program that has no arm for it and the check has to happen before the first
//! one turns up. A control kind and a row kind are answers to a question the caller asked, in a
//! call it wrote, and `quorra_control_kind_name` and `quorra_row_kind_name` are there for the number it
//! did not expect. Widening `quorra_abi_check` would change the signature of the one function every
//! compiled caller already calls in `main`, which is precisely the hazard the four shapes were
//! chosen against.

use pdf_model::view::{Markup, WidgetAppearances};
use pdf_model::viewer_preferences::PageMode;
use viewer_core::{
    Event, FocusMove, PageTarget, PointerAction, PresentationMode, Purpose, RestrictionLevel,
    Selection, Zoom,
};
use viewer_host::ControlKind as HostControl;

/// What a C caller is told an event is.
///
/// The numbers are the ABI. A kind added later takes the next one and never reuses an old one;
/// [`EventKind::COUNT`] moves with it and is what `quorra_abi_check` compares against the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum EventKind {
    /// [`viewer_core::Event::Opened`].
    Opened = 0,
    /// [`viewer_core::Event::OpenFailed`].
    OpenFailed = 1,
    /// [`viewer_core::Event::PasswordRequired`].
    PasswordRequired = 2,
    /// [`viewer_core::Event::Closed`].
    Closed = 3,
    /// [`viewer_core::Event::PageChanged`].
    PageChanged = 4,
    /// [`viewer_core::Event::NeedsRender`].
    NeedsRender = 5,
    /// [`viewer_core::Event::Damage`].
    Damage = 6,
    /// [`viewer_core::Event::OpenUri`].
    OpenUri = 7,
    /// [`viewer_core::Event::NeedsFile`].
    NeedsFile = 8,
    /// [`viewer_core::Event::Transition`].
    Transition = 9,
    /// [`viewer_core::Event::Dirty`].
    Dirty = 10,
    /// [`viewer_core::Event::Saved`].
    Saved = 11,
    /// [`viewer_core::Event::Extracted`].
    Extracted = 12,
    /// [`viewer_core::Event::Refused`].
    Refused = 13,
    /// [`viewer_core::Event::Reported`].
    Reported = 14,
    /// [`viewer_core::Event::Searched`].
    Searched = 15,
    /// [`viewer_core::Event::Asking`] — the *ask* level's question. Answer with `quorra_answer`.
    Asking = 16,
    /// [`viewer_core::Event::Warned`] — the *warn* level's sentence, after the edit.
    Warned = 17,
    /// [`viewer_core::Event::AttachmentsChanged`] — ask `quorra_attachments_read` again.
    AttachmentsChanged = 18,
    /// [`viewer_core::Event::Submit`] — §12.7.6.2's composed request, for a caller with a
    /// network. `quorra_event_bytes` hands over its body.
    Submit = 19,
    /// [`viewer_core::Event::Copied`] — `quorra_copy` went ahead. `quorra_events_copied` hands over
    /// the text.
    Copied = 20,
    /// [`viewer_core::Event::Printing`] — `quorra_print` went ahead and this document is
    /// interpreted for paper until `quorra_print_finish`.
    Printing = 21,
    /// [`viewer_core::Event::AskingToRunScripts`] — RFC 0008 section 6.3's one question per
    /// document, sent at `QUORRA_SCRIPTS_ASK` and answered with `quorra_answer_scripts` (ADRs
    /// 1616, 2061).
    AskingToRunScripts = 22,
    /// [`viewer_core::Event::ScriptAsking`] — a script's `app.alert` or `app.response`, read with
    /// `quorra_event_script_question` and answered with `quorra_answer_script` (ADRs 1628, 2061).
    ScriptAsking = 23,
    /// [`viewer_core::Event::ScriptQuestionWithdrawn`] — the question a script put is withdrawn,
    /// its wait run out (ADR 1643).
    ScriptQuestionWithdrawn = 24,
    /// [`viewer_core::Event::Beep`] — a document's script asked for a sound, which is the
    /// caller's to play (ADR 1702).
    Beep = 25,
    /// [`viewer_core::Event::SignaturePoliciesPublished`] — §12.8.3.4.4's signatures name servers
    /// where a copy of their policy's document is published. `quorra_events_describe` gives each
    /// URL; fetching one is a decision about the caller's machine, and `quorra_event_policy_bind`
    /// compares the copy with the signer's digest (ADRs 1738, 3169).
    SignaturePoliciesPublished = 26,
    /// [`viewer_core::Event::Console`] — a document's script asked something of the host's
    /// console, which `quorra_events_describe` words (ADR 1771).
    Console = 27,
    /// [`viewer_core::Event::Media`] — §13.2.2 called a rendition's clip viable and the reader's
    /// level let it through. `quorra_events_describe` says what it is and `quorra_event_bytes`
    /// gives an embedded clip's data; starting a player is the caller's decision (ADR 1961).
    Media = 28,
    /// [`viewer_core::Event::Archiving`] — `quorra_archive` was granted and the conversion has run
    /// before the call returned: `quorra_archived` says how it went (ADR 1954).
    Archiving = 29,
    /// [`viewer_core::Event::ListOpens`] — `quorra_opening_list` was granted: display the
    /// choice field's drop-down list now, and call `quorra_opened_list` once it is shown.
    /// `quorra_events_describe` gives the field's fully qualified name (ADR 2791).
    ListOpens = 30,
    /// [`viewer_core::Event::RecipientRequired`] — §7.6.5.1: no recipient list names the
    /// certificate `quorra_recipient_key` supplied, or none was supplied (ADR 2822).
    RecipientRequired = 31,
    /// [`viewer_core::Event::OperateMedia`] — §12.6.4.14's rendition action asked to stop, pause or
    /// resume the rendition associated with a screen annotation. `quorra_events_describe` names the
    /// operation and the annotation; a caller that handed the clip to a player it can command may
    /// do it there, and one that cannot says so (ADR 3433).
    OperateMedia = 32,
    /// [`viewer_core::Event::Poster`] — §13.4's Table 306 `/Poster` true on a movie annotation of
    /// a page that came onto the screen. `quorra_event_bytes` hands the movie file; a window this
    /// library drives decodes its first picture itself and hands it through the picture calls
    /// (`quorra_window_pictures`), and a caller of the bare viewer may do the same with a decoder
    /// of its own (ADR 3609).
    Poster = 33,
    /// [`viewer_core::Event::FreshCopyOffered`] — §7.5.6's update refused for a file encrypted on
    /// an identifier it does not state, or for one whose cross-reference table was rebuilt (ADR
    /// 10241), with a whole copy offered in its place.
    /// `quorra_events_describe` gives the refusal; `quorra_save_fresh_copy` writes the copy
    /// (ADRs 4172 and 4219).
    FreshCopyOffered = 34,
    /// [`viewer_core::Event::FreshCopy`] — the whole copy, which `quorra_event_bytes` hands
    /// over for the caller to write to the file the person chose (ADR 4219).
    FreshCopy = 35,
    /// [`viewer_core::Event::LayersChanged`] — ask `quorra_layers_read` again: a group's state
    /// moved, or the list did with the pages on the screen (ADR 9769).
    LayersChanged = 36,
    /// [`viewer_core::Event::Appended`] — a save of a document the viewer reads from disk.
    /// `quorra_event_bytes` hands what the update appends, and **not a file**: it goes after a copy
    /// of the document's own, whose length `quorra_event_appended` gives (ADR 10158). A viewer
    /// opened with `quorra_open` holds its document's bytes, and is answered [`Self::Saved`]; a
    /// window this library drives writes its own saves.
    Appended = 37,
    /// [`viewer_core::Event::PassedNoEdit`] — an undo or a redo took back or gave back what the
    /// document did to its own fields, or nothing: no edit of the person's was crossed. A caller
    /// that keeps the person's edits to make them again elsewhere leaves that undo out (ADR 10167).
    PassedNoEdit = 38,
    /// [`viewer_core::Event::PagesRearranged`] — the pages are in another order, or are others: what was
    /// read of a page by its number is of another, so the outline and the list of pages are read again
    /// (ADR 11675).
    PagesRearranged = 39,
}

impl EventKind {
    /// How many kinds this build has.
    ///
    /// **The number a C caller checks its header against**, which is the whole of what this ABI
    /// can offer in place of a build failure. It is written out rather than counted by a macro so
    /// that adding a variant is a line a person writes beside the variant, in the same commit.
    pub const COUNT: u32 = 40;

    /// Which kind an event is.
    ///
    /// Exhaustive over [`viewer_core::Event`] with no catch-all arm, deliberately: a message
    /// added to that crate has to fail to compile here, because this is the last place in the
    /// program where a compiler can still say so.
    #[must_use]
    pub const fn of(event: &Event) -> Self {
        match event {
            Event::Opened { .. } => Self::Opened,
            Event::OpenFailed { .. } => Self::OpenFailed,
            Event::PasswordRequired { .. } => Self::PasswordRequired,
            Event::Closed(_) => Self::Closed,
            Event::PageChanged { .. } => Self::PageChanged,
            Event::NeedsRender(_) => Self::NeedsRender,
            Event::Damage(_) => Self::Damage,
            Event::OpenUri { .. } => Self::OpenUri,
            Event::NeedsFile { .. } => Self::NeedsFile,
            Event::Transition { .. } => Self::Transition,
            Event::Dirty { .. } => Self::Dirty,
            Event::Saved { .. } => Self::Saved,
            Event::Appended { .. } => Self::Appended,
            Event::Extracted { .. } => Self::Extracted,
            // The person asked for something and it was not done, for a reason in a sentence. No
            // function of this interface asks for it yet.
            Event::Refused { .. } | Event::HeldInPlace { .. } => Self::Refused,
            // Said only to a seat that offered a name for a viewer of its own, which this library's
            // callers cannot do.
            Event::Reported { .. } | Event::ReachedElsewhere { .. } => Self::Reported,
            Event::Searched { .. } => Self::Searched,
            Event::Asking { .. } => Self::Asking,
            Event::Warned { .. } => Self::Warned,
            Event::AttachmentsChanged { .. } => Self::AttachmentsChanged,
            Event::LayersChanged { .. } => Self::LayersChanged,
            Event::PassedNoEdit { .. } => Self::PassedNoEdit,
            Event::PagesRearranged { .. } => Self::PagesRearranged,
            Event::Submit { .. } => Self::Submit,
            Event::Copied { .. } => Self::Copied,
            Event::Printing { .. } => Self::Printing,
            Event::AskingToRunScripts { .. } => Self::AskingToRunScripts,
            Event::ScriptAsking { .. } => Self::ScriptAsking,
            Event::ScriptQuestionWithdrawn { .. } => Self::ScriptQuestionWithdrawn,
            Event::Beep { .. } => Self::Beep,
            Event::SignaturePoliciesPublished { .. } => Self::SignaturePoliciesPublished,
            Event::Console { .. } => Self::Console,
            Event::Media { .. } => Self::Media,
            Event::OperateMedia { .. } => Self::OperateMedia,
            Event::Poster { .. } => Self::Poster,
            Event::FreshCopyOffered { .. } => Self::FreshCopyOffered,
            Event::FreshCopy { .. } => Self::FreshCopy,
            Event::Archiving { .. } => Self::Archiving,
            Event::ListOpens { .. } => Self::ListOpens,
            Event::RecipientRequired { .. } => Self::RecipientRequired,
        }
    }

    /// The name, as `viewer-core` spells the variant, NUL-terminated for `const char *`.
    ///
    /// What a caller prints for a kind it has no arm for. It is a *name* rather than a sentence
    /// because it is the one thing that is true of every event of the kind; the sentence is
    /// `quorra_events_describe`, which reads the event itself.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Opened => "Opened\0",
            Self::OpenFailed => "OpenFailed\0",
            Self::PasswordRequired => "PasswordRequired\0",
            Self::Closed => "Closed\0",
            Self::PageChanged => "PageChanged\0",
            Self::NeedsRender => "NeedsRender\0",
            Self::Damage => "Damage\0",
            Self::OpenUri => "OpenUri\0",
            Self::NeedsFile => "NeedsFile\0",
            Self::Transition => "Transition\0",
            Self::Dirty => "Dirty\0",
            Self::Saved => "Saved\0",
            Self::Appended => "Appended\0",
            Self::Extracted => "Extracted\0",
            Self::Refused => "Refused\0",
            Self::Reported => "Reported\0",
            Self::Searched => "Searched\0",
            Self::Asking => "Asking\0",
            Self::Warned => "Warned\0",
            Self::AttachmentsChanged => "AttachmentsChanged\0",
            Self::Submit => "Submit\0",
            Self::Copied => "Copied\0",
            Self::Printing => "Printing\0",
            Self::AskingToRunScripts => "AskingToRunScripts\0",
            Self::ScriptAsking => "ScriptAsking\0",
            Self::ScriptQuestionWithdrawn => "ScriptQuestionWithdrawn\0",
            Self::Beep => "Beep\0",
            Self::SignaturePoliciesPublished => "SignaturePoliciesPublished\0",
            Self::Console => "Console\0",
            Self::Media => "Media\0",
            Self::Archiving => "Archiving\0",
            Self::ListOpens => "ListOpens\0",
            Self::RecipientRequired => "RecipientRequired\0",
            Self::OperateMedia => "OperateMedia\0",
            Self::Poster => "Poster\0",
            Self::FreshCopyOffered => "FreshCopyOffered\0",
            Self::FreshCopy => "FreshCopy\0",
            Self::LayersChanged => "LayersChanged\0",
            Self::PassedNoEdit => "PassedNoEdit\0",
            Self::PagesRearranged => "PagesRearranged\0",
        }
    }

    /// The name for a number, or `None` for one this build does not define.
    ///
    /// The lookup a caller makes when it has a kind it does not recognise — which is exactly the
    /// case where it *cannot* have got the number from this enumeration, so the conversion has to
    /// be fallible and has to be refusable.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Opened,
            1 => Self::OpenFailed,
            2 => Self::PasswordRequired,
            3 => Self::Closed,
            4 => Self::PageChanged,
            5 => Self::NeedsRender,
            6 => Self::Damage,
            7 => Self::OpenUri,
            8 => Self::NeedsFile,
            9 => Self::Transition,
            10 => Self::Dirty,
            11 => Self::Saved,
            12 => Self::Extracted,
            13 => Self::Refused,
            14 => Self::Reported,
            15 => Self::Searched,
            16 => Self::Asking,
            17 => Self::Warned,
            18 => Self::AttachmentsChanged,
            19 => Self::Submit,
            20 => Self::Copied,
            21 => Self::Printing,
            22 => Self::AskingToRunScripts,
            23 => Self::ScriptAsking,
            24 => Self::ScriptQuestionWithdrawn,
            25 => Self::Beep,
            26 => Self::SignaturePoliciesPublished,
            27 => Self::Console,
            28 => Self::Media,
            29 => Self::Archiving,
            30 => Self::ListOpens,
            31 => Self::RecipientRequired,
            32 => Self::OperateMedia,
            33 => Self::Poster,
            34 => Self::FreshCopyOffered,
            35 => Self::FreshCopy,
            36 => Self::LayersChanged,
            37 => Self::Appended,
            38 => Self::PassedNoEdit,
            39 => Self::PagesRearranged,
            _ => return None,
        })
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Which of [`viewer_core::PageTarget`]'s six a `quorra_go_to_page` call means.
///
/// Two arguments in C where Rust has one enum, because [`PageTarget::Index`] and
/// [`PageTarget::Relative`] carry a number and the other four carry nothing. The number is
/// ignored for those four rather than being required to be zero: a caller writing
/// `quorra_go_to_page(v, QUORRA_PAGE_NEXT, 0, &events)` and one writing `-1` mean the same thing, and
/// refusing one of them would be this boundary inventing a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PageTargetKind {
    /// A zero-based index, which the argument carries.
    Index = 0,
    /// The first page.
    First = 1,
    /// The last page.
    Last = 2,
    /// The next page, or nowhere if this is the last.
    Next = 3,
    /// The previous page.
    Previous = 4,
    /// A signed number of pages from here, which the argument carries.
    Relative = 5,
}

impl PageTargetKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Index,
            1 => Self::First,
            2 => Self::Last,
            3 => Self::Next,
            4 => Self::Previous,
            5 => Self::Relative,
            _ => return None,
        })
    }

    /// The `viewer-core` target, given the argument the caller passed beside the kind.
    ///
    /// `None` where the argument does not fit: a page index is a `usize` and this boundary takes
    /// an `int64_t`, so a negative index is a caller's mistake rather than a page.
    #[must_use]
    pub fn target(self, argument: i64) -> Option<PageTarget> {
        Some(match self {
            Self::Index => PageTarget::Index(usize::try_from(argument).ok()?),
            Self::First => PageTarget::First,
            Self::Last => PageTarget::Last,
            Self::Next => PageTarget::Next,
            Self::Previous => PageTarget::Previous,
            Self::Relative => PageTarget::Relative(isize::try_from(argument).ok()?),
        })
    }
}

/// Which of [`viewer_core::Zoom`]'s six a `quorra_zoom` call means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ZoomKind {
    /// The whole page, as large as fits.
    FitPage = 0,
    /// The page's width.
    FitWidth = 1,
    /// The page's height.
    FitHeight = 2,
    /// A fixed magnification, which the argument carries.
    Scale = 3,
    /// One step larger.
    In = 4,
    /// One step smaller.
    Out = 5,
}

impl ZoomKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::FitPage,
            1 => Self::FitWidth,
            2 => Self::FitHeight,
            3 => Self::Scale,
            4 => Self::In,
            5 => Self::Out,
            _ => return None,
        })
    }

    /// The `viewer-core` zoom, given the scale the caller passed beside the kind.
    #[must_use]
    pub const fn zoom(self, scale: f32) -> Zoom {
        match self {
            Self::FitPage => Zoom::FitPage,
            Self::FitWidth => Zoom::FitWidth,
            Self::FitHeight => Zoom::FitHeight,
            Self::Scale => Zoom::Scale(scale),
            Self::In => Zoom::In,
            Self::Out => Zoom::Out,
        }
    }

    /// The kind and the scale for a magnification the viewer answered with.
    ///
    /// [`Self::zoom`]'s inverse, and this enumeration's first use in the *answering* direction —
    /// `quorra_view` hands a caller a magnification to hand back, which is what the four shapes in
    /// this module's own documentation call an enumeration this ABI answers with. Exhaustive over
    /// `viewer_core::Zoom`, so a seventh magnification stops the build here.
    ///
    /// The scale is meaningless for every kind but [`Self::Scale`], exactly as it is on the way
    /// in; zero is what a caller reads for the others, and it is not to be given a meaning.
    #[must_use]
    pub const fn of(zoom: Zoom) -> (Self, f32) {
        match zoom {
            Zoom::FitPage => (Self::FitPage, 0.0),
            Zoom::FitWidth => (Self::FitWidth, 0.0),
            Zoom::FitHeight => (Self::FitHeight, 0.0),
            Zoom::Scale(scale) => (Self::Scale, scale),
            Zoom::In => (Self::In, 0.0),
            Zoom::Out => (Self::Out, 0.0),
        }
    }
}

/// The pixel layout of a raster this ABI hands over.
///
/// **One variant, and the reason it is a number at all is ADR 0247's first amendment.**
/// `pdf_render::RasterFormat` is not `#[non_exhaustive]`, precisely so that a second layout fails
/// to compile in every consumer — this crate included. [`Self::of`] is exhaustive over that enum,
/// so a second layout stops the build *here*, where a person has to decide what number C gets for
/// it, rather than reaching a caller that would blit it as RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PixelFormat {
    /// Four bytes per pixel: red, green, blue, alpha, straight alpha, no row padding.
    Rgba8 = 0,
}

impl PixelFormat {
    /// Which layout a raster is in.
    #[must_use]
    pub const fn of(format: pdf_render::RasterFormat) -> Self {
        match format {
            pdf_render::RasterFormat::Rgba8 => Self::Rgba8,
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Which of §12.5.5's three situations [`viewer_core::Command::Pointer`] reports.
///
/// Taken, so a number outside the four is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PointerKind {
    /// The pointer moved with no button down.
    Moved = 0,
    /// The button went down.
    Pressed = 1,
    /// The pointer moved with the button held, which extends a selection.
    Dragged = 2,
    /// The button came up, which is what activates a link.
    Released = 3,
}

impl PointerKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Moved,
            1 => Self::Pressed,
            2 => Self::Dragged,
            3 => Self::Released,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn action(self) -> PointerAction {
        match self {
            Self::Moved => PointerAction::Moved,
            Self::Pressed => PointerAction::Pressed,
            Self::Dragged => PointerAction::Dragged,
            Self::Released => PointerAction::Released,
        }
    }
}

/// What [`viewer_core::Command::Select`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum SelectKind {
    /// Everything the page reads back as.
    All = 0,
    /// Nothing.
    None = 1,
}

impl SelectKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::All,
            1 => Self::None,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn selection(self) -> Selection {
        match self {
            Self::All => Selection::All,
            Self::None => Selection::None,
        }
    }
}

/// Which way §12.5.1's tab key moves the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum FocusKind {
    /// The next annotation, wrapping at the end. What the tab key means.
    Next = 0,
    /// The previous one. What shift-tab means.
    Previous = 1,
    /// Nothing focused.
    None = 2,
}

impl FocusKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Next,
            1 => Self::Previous,
            2 => Self::None,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn moved(self) -> FocusMove {
        match self {
            Self::Next => FocusMove::Next,
            Self::Previous => FocusMove::Previous,
            Self::None => FocusMove::None,
        }
    }
}

/// How much of what a document asserts over its reader this viewer obeys.
///
/// Two of `CLAUDE.md`'s four levels, and the other two are a *question* rather than a level — see
/// [`viewer_core::RestrictionLevel`], which says why shipping them as numbers nothing answers
/// would be worse than not shipping them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum RestrictKind {
    /// Obey what the document asserts.
    On = 0,
    /// Ignore it and perform the operation. The default, for every operation (ADR 1144).
    Off = 1,
    /// Ask first: a `QUORRA_EVENT_ASKING` the caller answers with `quorra_answer`.
    Ask = 2,
    /// Perform the operation, then say what the document asserted: a `QUORRA_EVENT_WARNED`.
    Warn = 3,
}

impl RestrictKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::On,
            1 => Self::Off,
            2 => Self::Ask,
            3 => Self::Warn,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn level(self) -> RestrictionLevel {
        match self {
            Self::On => RestrictionLevel::On,
            Self::Off => RestrictionLevel::Off,
            Self::Ask => RestrictionLevel::Ask,
            Self::Warn => RestrictionLevel::Warn,
        }
    }
}

/// Which operation a restriction level is being set for — `CLAUDE.md`'s levels, per restriction.
///
/// The numbers are `viewer_core::RestrictionPolicy::OPERATIONS`'s order, which is the one order
/// the wire, this ABI and a command line all enumerate a policy in (ADR 1144). A number added to
/// the end is a value an old caller never passes, so `QUORRA_ABI_VERSION` does not move for one
/// (ADR 0576 section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum RestrictedKind {
    /// §7.6.4.2's bit 5: taking text out of the document — `quorra_copy`.
    Copy = 0,
    /// Bit 6: adding or changing an annotation.
    Annotate = 1,
    /// Bits 6 and 9: putting a value into a field the document already holds.
    FillInForm = 2,
    /// Bit 3: printing — `quorra_print`.
    Print = 3,
    /// Bit 4: every other change to the document, which is what an embedded file is.
    Modify = 4,
    /// Bit 11: taking pages into a new document. **No entry point performs it yet**, for
    /// [`RestrictedKind::Print`]'s reason.
    Assemble = 5,
    /// §12.11.6: going on with a document at all, where the requirements it states and this
    /// library cannot meet total more penalty than §12.11.3 admits.
    ///
    /// **Not one of Table 22's positions**, which is why this arm's comment names a different
    /// clause from every other: a security handler withholds nothing here. It is answered where
    /// `quorra_open` is, so at [`RestrictKind::On`] a caller is handed a refusal and no
    /// `Opened` event at all, and at [`RestrictKind::Ask`] an `Asking` it answers with
    /// `quorra_answer` (ADR 1167).
    Process = 6,
    /// Bit 12: printing at a quality a copy of the document could be rebuilt from.
    ///
    /// **A second operation beside [`RestrictedKind::Print`] rather than a second answer to it**,
    /// because Table 22 states two consequences: bit 3 clear withholds printing, and bit 12 clear
    /// limits a print that goes ahead anyway. `quorra_print` asks both, and
    /// `quorra_printing_fidelity` is what bit 12's answer came to (ADR 1203).
    PrintFaithfully = 7,
    /// §13.2.4.2's Table 286 `/TF`: handing an embedded media clip to a player, which needs the
    /// temporary file the entry governs. Asked where a rendition action is activated (ADR 1961).
    Media = 8,
    /// XFA 3.3 page 402's `$event.cancelAction` under a hybrid form's `preSave` event: the
    /// document's script declining its reader's save. Asked where the save is (ADR 2763).
    Save = 9,
    /// §12.2's Table 147 `/Enforce`: changing, in the host's interface, a viewer preference the
    /// document enforces — today the print scaling `quorra_print`'s dialogue offers. The owner's
    /// default for it is `warn` (`doc/questions/A834`, ADR 2840).
    Enforce = 10,
    /// §12.7.4.1's Table 227 bit 1 and §12.5.3's Table 167 bit 7, `ReadOnly`: filling in a field
    /// or retyping an annotation the document marks read-only. Its default level is
    /// [`RestrictKind::On`], the owner's (`doc/questions/A1156`, ADR 4007).
    ReadOnly = 11,
    /// §8.11.4.3's Table 99 `/Locked`: switching, from a layer panel, a group the configuration
    /// locks — `quorra_set_group` (ADR 4008).
    LockedLayer = 12,
    /// §12.8.2.2's Table 257: a change that whoever certified the document does not allow, asked beside
    /// the change's own operation and once in a document. Its default level is [`RestrictKind::Ask`]
    /// (ADR 11520).
    Certified = 13,
}

impl RestrictedKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Copy,
            1 => Self::Annotate,
            2 => Self::FillInForm,
            3 => Self::Print,
            4 => Self::Modify,
            5 => Self::Assemble,
            6 => Self::Process,
            7 => Self::PrintFaithfully,
            8 => Self::Media,
            9 => Self::Save,
            10 => Self::Enforce,
            11 => Self::ReadOnly,
            12 => Self::LockedLayer,
            13 => Self::Certified,
            _ => return None,
        })
    }

    /// What `pdf-model` calls it.
    #[must_use]
    pub const fn operation(self) -> pdf_model::restriction::Operation {
        use pdf_model::restriction::Operation as O;
        match self {
            Self::Copy => O::Extract,
            Self::Annotate => O::Annotate,
            Self::FillInForm => O::FillInForm,
            Self::Print => O::Print,
            Self::Modify => O::Modify,
            Self::Assemble => O::Assemble,
            Self::Process => O::Process,
            Self::PrintFaithfully => O::PrintFaithfully,
            Self::Media => O::HandOverMedia,
            Self::Save => O::Save,
            Self::Enforce => O::OverridePreference,
            Self::ReadOnly => O::ChangeReadOnly,
            Self::LockedLayer => O::SwitchLockedLayer,
            Self::Certified => O::BreakCertification,
        }
    }
}

/// What a reader does where §12.8.4's material settles nothing about revocation.
///
/// **ADR 1067's rule is not what this expresses.** A `Revocation::Good` stays "only ever the output
/// of arithmetic this program performed" whatever a caller passes; what this decides is whether a
/// verdict resting on an undetermined status is one this reader will act on. RFC 5280 section 6.3.3
/// ends by returning the status `UNDETERMINED` where nothing settled it, and its remedy — fetch a
/// newer list — is the one branch a document cannot supply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AcceptKind {
    /// Nothing short of a status this program computed will do. The default.
    RevocationMustBeGood = 0,
    /// An undetermined status is admitted, and the reason travels into the verdict.
    UnknownRevocationAccepted = 1,
}

impl AcceptKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::RevocationMustBeGood,
            1 => Self::UnknownRevocationAccepted,
            _ => return None,
        })
    }

    /// What `pdf-signature` calls it.
    #[must_use]
    pub const fn acceptance(self) -> pdf_signature::verdict::Acceptance {
        match self {
            Self::RevocationMustBeGood => pdf_signature::verdict::Acceptance::RevocationMustBeGood,
            Self::UnknownRevocationAccepted => {
                pdf_signature::verdict::Acceptance::UnknownRevocationAccepted
            }
        }
    }
}

/// Where `quorra_attach` puts the file: [`viewer_core::AttachHome`], numbered for C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AttachKind {
    /// §7.7.4's `/EmbeddedFiles` tree — the document as a whole.
    Document = 0,
    /// §12.5.6.15's annotation on the page under the point the call carries.
    Page = 1,
}

impl AttachKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Document,
            1 => Self::Page,
            _ => return None,
        })
    }
}

/// ISO 32000-2 Table 29's `/PageLayout`, in the order that table states its six values.
///
/// A kind of its own rather than a place in `quorra_abi_check`, for the reason `RowKind` and
/// `ControlKind` are: this is the answer to a call the caller wrote, and an event is what arrives
/// unasked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum LayoutKind {
    /// "Display one page at a time." Table 29's default.
    SinglePage = 0,
    /// "Display the pages in one column."
    OneColumn = 1,
    /// "Display the pages in two columns, with odd-numbered pages on the left."
    TwoColumnLeft = 2,
    /// "Display the pages in two columns, with odd-numbered pages on the right."
    TwoColumnRight = 3,
    /// "Display the pages two at a time, with odd-numbered pages on the left."
    TwoPageLeft = 4,
    /// "Display the pages two at a time, with odd-numbered pages on the right."
    TwoPageRight = 5,
}

impl LayoutKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::SinglePage,
            1 => Self::OneColumn,
            2 => Self::TwoColumnLeft,
            3 => Self::TwoColumnRight,
            4 => Self::TwoPageLeft,
            5 => Self::TwoPageRight,
            _ => return None,
        })
    }

    /// What `pdf-model` calls it.
    #[must_use]
    pub const fn layout(self) -> pdf_model::viewer_preferences::PageLayout {
        use pdf_model::viewer_preferences::PageLayout;
        match self {
            Self::SinglePage => PageLayout::SinglePage,
            Self::OneColumn => PageLayout::OneColumn,
            Self::TwoColumnLeft => PageLayout::TwoColumnLeft,
            Self::TwoColumnRight => PageLayout::TwoColumnRight,
            Self::TwoPageLeft => PageLayout::TwoPageLeft,
            Self::TwoPageRight => PageLayout::TwoPageRight,
        }
    }

    /// The arrangement `pdf-model` read, which is what `quorra_opening` answers with.
    ///
    /// The inverse of [`Self::layout`], and it arrived with the other half of the queries: a
    /// caller could *set* Table 29's arrangement with `quorra_layout` and could not ask what the
    /// catalogue opens in, which is the entry §7.7.2 states as an instruction to the window.
    #[must_use]
    pub const fn of(layout: pdf_model::viewer_preferences::PageLayout) -> Self {
        use pdf_model::viewer_preferences::PageLayout;
        match layout {
            PageLayout::SinglePage => Self::SinglePage,
            PageLayout::OneColumn => Self::OneColumn,
            PageLayout::TwoColumnLeft => Self::TwoColumnLeft,
            PageLayout::TwoColumnRight => Self::TwoColumnRight,
            PageLayout::TwoPageLeft => Self::TwoPageLeft,
            PageLayout::TwoPageRight => Self::TwoPageRight,
        }
    }
}

/// Which of ISO 32000-2 §14.8.2.5's two content orders a copy's text came back in.
///
/// A kind of its own, for the reason [`LayoutKind`] is one: this is the answer to a call the
/// caller wrote rather than something that arrives unasked, so it needs no place in
/// [`crate::abi::identity::quorra_abi_check`].
///
/// **And it has no `name` or `count` entry point, unlike [`ControlKind`] and [`RowKind`].** Those
/// exist for an enumeration that may *grow* under a compiled caller; §14.8.2.5.1 defines exactly
/// two orders and a third would be a change to the standard rather than to this build. A pair of
/// functions guarding against a case the specification forecloses is machinery pretending to be
/// caution (`CLAUDE.md` principle 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum OrderKind {
    /// §14.8.2.5.1's logical content order, "a depth-first traversal of the document's logical
    /// structure".
    Logical = 0,
    /// §14.8.2.5.1's page content order, "the sequencing of graphics objects within a page's
    /// content stream" — which is what a selection is measured in and what a caller gets where
    /// the structure tree could not give the other.
    PageContent = 1,
}

impl OrderKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Logical,
            1 => Self::PageContent,
            _ => return None,
        })
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// What the hosts call it.
    ///
    /// Exhaustive over [`viewer_host::ContentOrder`], which is the property this module exists
    /// for: an order added there fails to compile *here*, in the last place a compiler can still
    /// say so, rather than reaching a caller as a number with no meaning.
    #[must_use]
    pub const fn of(order: viewer_host::ContentOrder) -> Self {
        match order {
            viewer_host::ContentOrder::Logical => Self::Logical,
            viewer_host::ContentOrder::PageContent => Self::PageContent,
        }
    }
}

/// Whether §12.4.4's presentation is running, as the host has said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PresentKind {
    /// A document being read. The default.
    Off = 0,
    /// A presentation: §12.4.4.2's nodes are respected and a page turn plays `/Trans`.
    On = 1,
}

impl PresentKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Off,
            1 => Self::On,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn mode(self) -> PresentationMode {
        match self {
            Self::Off => PresentationMode::Off,
            Self::On => PresentationMode::On,
        }
    }
}

/// Who draws §12.7's widget appearances — §6.3.2.2's "unless otherwise instructed".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum DelegateKind {
    /// This library draws them, which is what §6.3.2.2 asks of a processor nobody has instructed.
    Drawn = 0,
    /// The caller draws them, so the page is interpreted without them.
    Delegated = 1,
}

impl DelegateKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Drawn,
            1 => Self::Delegated,
            _ => return None,
        })
    }

    /// What `pdf-model` calls it.
    #[must_use]
    pub const fn appearances(self) -> WidgetAppearances {
        match self {
            Self::Drawn => WidgetAppearances::Drawn,
            Self::Delegated => WidgetAppearances::Delegated,
        }
    }
}

/// Which of §12.5.6.10's four text markup annotations to add over what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum MarkupKind {
    /// Table 182's `Highlight`.
    Highlight = 0,
    /// Table 182's `Underline`.
    Underline = 1,
    /// Table 182's `StrikeOut`.
    StrikeOut = 2,
    /// Table 182's `Squiggly`.
    Squiggly = 3,
}

impl MarkupKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Highlight,
            1 => Self::Underline,
            2 => Self::StrikeOut,
            3 => Self::Squiggly,
            _ => return None,
        })
    }

    /// What `pdf-model` calls it.
    #[must_use]
    pub const fn markup(self) -> Markup {
        match self {
            Self::Highlight => Markup::Highlight,
            Self::Underline => Markup::Underline,
            Self::StrikeOut => Markup::StrikeOut,
            Self::Squiggly => Markup::Squiggly,
        }
    }
}

/// What a file the viewer asks for is wanted for.
///
/// Both taken and answered — [`viewer_core::Event::NeedsFile`] states it and
/// [`viewer_core::Command::Supply`] echoes it back — so it has both conversions, and the one from
/// Rust is exhaustive so that a second purpose fails to compile here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PurposeKind {
    /// §12.7.6.4's import-data action: the file holds §12.7.8's form data.
    ImportData = 0,
    /// §12.6.4.4's embedded go-to: Table 204's `/F`, the target's root document, which is a PDF.
    TargetRoot = 1,
    /// §12.6.4.3's remote go-to: Table 203's `/F`, the file the destination is in, also a PDF.
    RemoteDocument = 2,
    /// §12.7.8's named page: Table 253's `/F`, the file one page of which becomes an appearance
    /// or a template page, also a PDF.
    NamedPage = 3,
    /// §12.6.4.7's thread action: Table 209's `/F`, the file the thread is in, also a PDF.
    ThreadDocument = 4,
    /// §12.6.4.6's launch action: Table 207's `/F`, opened only if its bytes are a PDF (ADR 1358).
    LaunchDocument = 5,
}

impl PurposeKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::ImportData,
            1 => Self::TargetRoot,
            2 => Self::RemoteDocument,
            3 => Self::NamedPage,
            4 => Self::ThreadDocument,
            5 => Self::LaunchDocument,
            _ => return None,
        })
    }

    /// Which purpose an event states.
    #[must_use]
    pub const fn of(purpose: Purpose) -> Self {
        match purpose {
            Purpose::ImportData => Self::ImportData,
            Purpose::TargetRoot => Self::TargetRoot,
            Purpose::RemoteDocument => Self::RemoteDocument,
            Purpose::NamedPage => Self::NamedPage,
            Purpose::ThreadDocument => Self::ThreadDocument,
            Purpose::LaunchDocument => Self::LaunchDocument,
        }
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn purpose(self) -> Purpose {
        match self {
            Self::ImportData => Purpose::ImportData,
            Self::TargetRoot => Purpose::TargetRoot,
            Self::RemoteDocument => Purpose::RemoteDocument,
            Self::NamedPage => Purpose::NamedPage,
            Self::ThreadDocument => Purpose::ThreadDocument,
            Self::LaunchDocument => Purpose::LaunchDocument,
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Which platform control a §12.7 field is, as `viewer_host::ControlKind` decided.
///
/// **Answered, so it is named and counted** — and it comes from `viewer-host` rather than from
/// `pdf_model::form` for the reason ADR 0246 gives: one variant per control a toolkit has for the
/// job, rather than one per §12.7.5 type, because the clause's choice field is two controls and its
/// button field is three. A C caller is a native host, so it takes that decision unchanged instead
/// of splitting the clause's taxonomy a fourth time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ControlKind {
    /// §12.7.5.3's text field.
    Entry = 0,
    /// §12.7.5.2.3's check box.
    Check = 1,
    /// §12.7.5.2.4's radio button.
    Radio = 2,
    /// §12.7.5.2.2's push button, which holds no value.
    Push = 3,
    /// §12.7.5.4's combo box — Table 233 bit 18 set.
    Combo = 4,
    /// §12.7.5.4's list box — bit 18 clear.
    List = 5,
    /// §12.7.5.5's signature field.
    Signature = 6,
    /// Table 226 makes `/FT` required and this field states none anywhere in its ancestry.
    Unstated = 7,
}

impl ControlKind {
    /// How many kinds this build has.
    ///
    /// Not part of `quorra_abi_check`, and the module comment says why: a control kind is an answer
    /// to a question the caller asked, where an event kind arrives unbidden.
    pub const COUNT: u32 = 8;

    /// Which kind a control is. Exhaustive over `viewer_host::ControlKind` with no catch-all.
    #[must_use]
    pub const fn of(control: &HostControl) -> Self {
        match control {
            HostControl::Entry { .. } => Self::Entry,
            HostControl::Check { .. } => Self::Check,
            HostControl::Radio { .. } => Self::Radio,
            HostControl::Push => Self::Push,
            HostControl::Combo { .. } => Self::Combo,
            HostControl::List { .. } => Self::List,
            HostControl::Signature => Self::Signature,
            HostControl::Unstated => Self::Unstated,
        }
    }

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Entry,
            1 => Self::Check,
            2 => Self::Radio,
            3 => Self::Push,
            4 => Self::Combo,
            5 => Self::List,
            6 => Self::Signature,
            7 => Self::Unstated,
            _ => return None,
        })
    }

    /// The name, NUL-terminated for `const char *`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Entry => "Entry\0",
            Self::Check => "Check\0",
            Self::Radio => "Radio\0",
            Self::Push => "Push\0",
            Self::Combo => "Combo\0",
            Self::List => "List\0",
            Self::Signature => "Signature\0",
            Self::Unstated => "Unstated\0",
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// What acting on a panel row does, as `viewer_host::RowAction` decided.
///
/// Answered, so it is named. The *payload* is read with a second accessor, because the four
/// actions carry four different things and a union of them would be a struct passed by value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum RowKind {
    /// §12.3.3: `quorra_activate` on the row's object.
    Activate = 0,
    /// §8.11.4.3: `quorra_set_group` on the row's object.
    Toggle = 1,
    /// §7.11.4: `quorra_extract` on the row's name.
    Extract = 2,
    /// A row that does nothing — §8.11.4.3's leading text string is a heading, not a layer.
    Inert = 3,
    /// A line of *What I Changed*: `quorra_window_change` goes to where it was done.
    ShowChange = 4,
    /// Everything after that line taken back, or everything up to it done again.
    BackTo = 5,
    /// That line taken out by itself.
    TakeOut = 6,
    /// The list written out, for the clipboard.
    CopyChanges = 7,
    /// A field of *About*: a line to type in, which begins with the row's name.
    Type = 8,
    /// Something to say of the document at once, or to take out of what it says.
    Say = 9,
    /// The list of all that is known written as a text beside the document.
    SaveKnown = 10,
}

impl RowKind {
    /// How many kinds this build has.
    pub const COUNT: u32 = 11;

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Activate,
            1 => Self::Toggle,
            2 => Self::Extract,
            3 => Self::Inert,
            4 => Self::ShowChange,
            5 => Self::BackTo,
            6 => Self::TakeOut,
            7 => Self::CopyChanges,
            8 => Self::Type,
            9 => Self::Say,
            10 => Self::SaveKnown,
            _ => return None,
        })
    }

    /// The name, NUL-terminated for `const char *`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Activate => "Activate\0",
            Self::Toggle => "Toggle\0",
            Self::Extract => "Extract\0",
            Self::Inert => "Inert\0",
            Self::ShowChange => "ShowChange\0",
            Self::BackTo => "BackTo\0",
            Self::TakeOut => "TakeOut\0",
            Self::CopyChanges => "CopyChanges\0",
            Self::Type => "Type\0",
            Self::Say => "Say\0",
            Self::SaveKnown => "SaveKnown\0",
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Which of the strings a field, a widget or an option carries a caller is asking for.
///
/// One `which` argument rather than one function per string, because they are all the same
/// two-call idiom over the same handle and index, and a function apiece would be six symbols
/// saying one thing. A number this build does not define is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum TextKind {
    /// §12.7.4.2's fully qualified name, which `quorra_set_field_text` addresses.
    Qualified = 0,
    /// The name §14.9.3 says a user interface shall show: Table 226's `/TU`, or the qualified
    /// name where the field states none.
    Shown = 1,
    /// Table 226's `/T`, the partial name.
    Partial = 2,
    /// What is displayed: Table 234's option label, or a widget's `/AP /N` on-state name.
    Label = 3,
    /// What §12.7.6.2 would export: Table 234's export value, or Table 230's `/Opt` entry.
    Export = 4,
}

impl TextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Qualified,
            1 => Self::Shown,
            2 => Self::Partial,
            3 => Self::Label,
            4 => Self::Export,
            _ => return None,
        })
    }
}

// --------------------------------------------------------------------------------------------- The
// enumerations of the other half of the queries (ADR 0576).
//
// Every one of them is *answered with* rather than taken, except `PreferenceKey`, `ShortfallKind`
// and the four `which` selectors, which are taken and refuse a number they do not define. The
// division is the module comment's and is not restated on each.
// ---------------------------------------------------------------------------------------------

/// Which part of §12.9's measurement `quorra_measure` answers with.
///
/// **A selector rather than seven entry points**, and the reason is the one thing a caller must
/// not be able to do: §12.9 has six quantities and a sentence over the *same* path, and seven
/// symbols would be six chances to be handed a string from a different reading of it.
///
/// [`Self::Sentence`] is the whole thing worded, and it is the only form §12.10's geospatial
/// reading crosses in, because every part of that reading is a statement about the map rather
/// than a quantity a unit can be put on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum MeasurePart {
    /// The whole measurement, worded as a window says it.
    Sentence = 0,
    /// Table 265's `/Name`, "\[a] descriptive text string or title of the viewport".
    Viewport = 1,
    /// Table 267's `/R`, "\[a] text string expressing the scale ratio of the drawing".
    Ratio = 2,
    /// The path's length, formatted through Table 267's `/D`.
    Length = 3,
    /// The area it encloses, formatted through `/A`.
    Area = 4,
    /// The angle at its last vertex, formatted through `/T`.
    Angle = 5,
    /// The slope of its last leg, formatted through `/S`.
    Slope = 6,
}

impl MeasurePart {
    /// The part for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Sentence,
            1 => Self::Viewport,
            2 => Self::Ratio,
            3 => Self::Length,
            4 => Self::Area,
            5 => Self::Angle,
            6 => Self::Slope,
            _ => return None,
        })
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Table 29's `/PageMode`: "how the document shall be displayed when opened".
///
/// Answered by `quorra_opening` beside [`LayoutKind`], because §7.7.2 states the two entries
/// separately and a host obeys them separately — one chooses a panel and the other an arrangement.
/// **Counted**, unlike the two-valued enumerations beside it: this table gained `/UseOC` in PDF 1.5
/// and `/UseAttachments` in PDF 1.6, so a caller compiled today may meet a seventh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PageModeKind {
    /// `UseNone`: "neither document outline nor thumbnail images visible". Table 29's default.
    UseNone = 0,
    /// `UseOutlines`: "document outline visible".
    UseOutlines = 1,
    /// `UseThumbs`: "thumbnail images visible".
    UseThumbs = 2,
    /// `FullScreen`: "full-screen mode, with no menu bar, window controls, or any other window
    /// visible".
    FullScreen = 3,
    /// `UseOC`: "optional content group panel visible".
    UseOptionalContent = 4,
    /// `UseAttachments`: "attachments panel visible".
    UseAttachments = 5,
}

impl PageModeKind {
    /// How many modes this build has.
    pub const COUNT: u32 = 6;

    /// The mode `pdf-model` read, which is exhaustive over Table 29's own list.
    #[must_use]
    pub const fn of(mode: PageMode) -> Self {
        match mode {
            PageMode::UseNone => Self::UseNone,
            PageMode::UseOutlines => Self::UseOutlines,
            PageMode::UseThumbs => Self::UseThumbs,
            PageMode::FullScreen => Self::FullScreen,
            PageMode::UseOptionalContent => Self::UseOptionalContent,
            PageMode::UseAttachments => Self::UseAttachments,
        }
    }

    /// The mode for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::UseNone,
            1 => Self::UseOutlines,
            2 => Self::UseThumbs,
            3 => Self::FullScreen,
            4 => Self::UseOptionalContent,
            5 => Self::UseAttachments,
            _ => return None,
        })
    }

    /// The name, NUL-terminated for `const char *`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::UseNone => "UseNone\0",
            Self::UseOutlines => "UseOutlines\0",
            Self::UseThumbs => "UseThumbs\0",
            Self::FullScreen => "FullScreen\0",
            Self::UseOptionalContent => "UseOC\0",
            Self::UseAttachments => "UseAttachments\0",
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Table 147's `/Direction`: "\[t]he predominant reading order for text".
///
/// Two values and no count, for [`OrderKind`]'s reason: the entry states exactly two names and a
/// third would be a different clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum DirectionKind {
    /// `L2R`: "left to right reading order". Table 147's default.
    LeftToRight = 0,
    /// `R2L`: "right to left … including vertical writing systems".
    RightToLeft = 1,
}

/// Table 147's four page-boundary entries, as one of Table 31's five boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum BoundaryKind {
    /// `/MediaBox`.
    Media = 0,
    /// `/CropBox`, which is the default of all four entries.
    Crop = 1,
    /// `/BleedBox`.
    Bleed = 2,
    /// `/TrimBox`.
    Trim = 3,
    /// `/ArtBox`.
    Art = 4,
}

/// Table 147's `/PrintScaling`: "\[t]he page scaling option that shall be selected".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PrintScalingKind {
    /// `AppDefault`: "the interactive PDF processor's default print scaling". The default.
    AppDefault = 0,
    /// `None`: "no page scaling".
    NoScaling = 1,
}

/// Table 147's `/Duplex`: "\[t]he paper handling option that shall be used when printing".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum DuplexKind {
    /// `Simplex`: "print single-sided".
    Simplex = 0,
    /// `DuplexFlipShortEdge`: "duplex and flip on the short edge of the sheet".
    FlipShortEdge = 1,
    /// `DuplexFlipLongEdge`: "duplex and flip on the long edge of the sheet".
    FlipLongEdge = 2,
}

/// Which entry of §12.2's Table 147 `quorra_preference` is being asked for.
///
/// **One keyed accessor rather than nineteen symbols or one struct**, and the argument is
/// [`crate::abi`]'s own, transposed from a command to a table. A struct passed by value would put
/// Table 147's *size* in the ABI, so an entry added by a later part of ISO 32000 would change a
/// type every caller has already compiled — the hazard [`crate::abi::layouts::QUORRA_ABI_VERSION`] exists to
/// catch and the one this header has only two instances of. A symbol apiece would be nineteen
/// exports for one table. A key is a **number**: an entry added later is a new constant beside a
/// function every caller already links, and a caller that meets a key it does not know prints it
/// with `quorra_preference_key_name`.
///
/// Every value answers as an `int64_t`, which is what makes one accessor possible: a boolean is
/// zero or one, an enumerated name is its own `QUORRA_…` number, and a count is itself. The three
/// entries Table 147 leaves genuinely optional answer [`crate::Status::NoAnswer`] where the
/// document states none, which is a different fact from a default and is why they are not given
/// one here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PreferenceKey {
    /// `/HideToolbar`, a boolean.
    HideToolbar = 0,
    /// `/HideMenubar`, a boolean.
    HideMenubar = 1,
    /// `/HideWindowUI`, a boolean.
    HideWindowUi = 2,
    /// `/FitWindow`, a boolean.
    FitWindow = 3,
    /// `/CenterWindow`, a boolean.
    CenterWindow = 4,
    /// `/DisplayDocTitle`, a boolean.
    DisplayDocTitle = 5,
    /// `/NonFullScreenPageMode`, a `QUORRA_PAGE_MODE_…`.
    NonFullScreenPageMode = 6,
    /// `/Direction`, a `QUORRA_DIRECTION_…`.
    Direction = 7,
    /// `/ViewArea`, a `QUORRA_BOUNDARY_…`.
    ViewArea = 8,
    /// `/ViewClip`, a `QUORRA_BOUNDARY_…`.
    ViewClip = 9,
    /// `/PrintArea`, a `QUORRA_BOUNDARY_…`.
    PrintArea = 10,
    /// `/PrintClip`, a `QUORRA_BOUNDARY_…`.
    PrintClip = 11,
    /// `/PrintScaling`, a `QUORRA_PRINT_SCALING_…`.
    PrintScaling = 12,
    /// `/Duplex`, a `QUORRA_DUPLEX_…`. Optional: no default is stated.
    Duplex = 13,
    /// `/PickTrayByPDFSize`, a boolean. Optional: "the value shall be … \[dependent] on the
    /// interactive PDF processor" where the document states none.
    PickTrayByPdfSize = 14,
    /// `/NumCopies`, a count. Optional, and the entry's own note makes an absent value the
    /// processor's default rather than one.
    NumCopies = 15,
    /// `/EnforcePrintScaling`, a boolean.
    EnforcePrintScaling = 16,
    /// `/PrintPageRange`, which is a *list* and so is refused here.
    ///
    /// Named rather than absent, and answering [`crate::Status::WrongKind`] rather than nothing:
    /// a key that simply did not exist would look to a caller like a table this build had not
    /// read, and this one says *ask the other function*. `quorra_preference_ranges` and
    /// `quorra_preference_range` are that function. Trap 5 in the small.
    PrintPageRange = 17,
}

impl PreferenceKey {
    /// How many entries of Table 147 this build answers for.
    pub const COUNT: u32 = 18;

    /// The key for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::HideToolbar,
            1 => Self::HideMenubar,
            2 => Self::HideWindowUi,
            3 => Self::FitWindow,
            4 => Self::CenterWindow,
            5 => Self::DisplayDocTitle,
            6 => Self::NonFullScreenPageMode,
            7 => Self::Direction,
            8 => Self::ViewArea,
            9 => Self::ViewClip,
            10 => Self::PrintArea,
            11 => Self::PrintClip,
            12 => Self::PrintScaling,
            13 => Self::Duplex,
            14 => Self::PickTrayByPdfSize,
            15 => Self::NumCopies,
            16 => Self::EnforcePrintScaling,
            17 => Self::PrintPageRange,
            _ => return None,
        })
    }

    /// The entry's own key in Table 147, NUL-terminated for `const char *`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::HideToolbar => "HideToolbar\0",
            Self::HideMenubar => "HideMenubar\0",
            Self::HideWindowUi => "HideWindowUI\0",
            Self::FitWindow => "FitWindow\0",
            Self::CenterWindow => "CenterWindow\0",
            Self::DisplayDocTitle => "DisplayDocTitle\0",
            Self::NonFullScreenPageMode => "NonFullScreenPageMode\0",
            Self::Direction => "Direction\0",
            Self::ViewArea => "ViewArea\0",
            Self::ViewClip => "ViewClip\0",
            Self::PrintArea => "PrintArea\0",
            Self::PrintClip => "PrintClip\0",
            Self::PrintScaling => "PrintScaling\0",
            Self::Duplex => "Duplex\0",
            Self::PickTrayByPdfSize => "PickTrayByPDFSize\0",
            Self::NumCopies => "NumCopies\0",
            Self::EnforcePrintScaling => "EnforcePrintScaling\0",
            Self::PrintPageRange => "PrintPageRange\0",
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Which of a page's readback shortfalls `quorra_readback_count` is being asked for.
///
/// **Not a report**, and [`viewer_core::Query::Readback`] says why at length: a code the standard
/// itself says "there is no way to determine what the character code represents" is an answer
/// rather than a failure of this program. Counted, because the causes are
/// `pdf_font::NamingGap`'s and that list has grown.
///
/// **This sentence said "§9.10.2's shortfalls" and the last of them is §9.7.5.1's**, which is a
/// different clause and a different kind of loss: a character drawn in the shape the substitute
/// had rather than the one the producer's CID named. ADR 0764.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ShortfallKind {
    /// A mapping whose answer is no characters.
    EmptyMapping = 0,
    /// A `/ToUnicode` that omits the code.
    IncompleteToUnicode = 1,
    /// A glyph name neither published list holds.
    UnlistedName = 2,
    /// A registered collection with nothing for the CID.
    UnnamedCid = 3,
    /// An `Identity` ordering and no `/ToUnicode`.
    UnaddressableCid = 4,
    /// A glyph selected by code that nothing names.
    UnnamedGlyph = 5,
    /// Every code the six above counted, which is what a status bar shows.
    UnnamedTotal = 6,
    /// Codes the font had no glyph for: drawn as nothing, and read back as nothing.
    WithoutAGlyph = 7,
    /// Codes whose glyph is blank, which is a space in most fonts and a defect in some.
    ReachingABlankGlyph = 8,
    /// Codes drawn standing up where the producer's CID named a vertical form (§9.7.5.1).
    WithoutAVerticalForm = 9,
}

impl ShortfallKind {
    /// How many counts this build answers for.
    pub const COUNT: u32 = 10;

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::EmptyMapping,
            1 => Self::IncompleteToUnicode,
            2 => Self::UnlistedName,
            3 => Self::UnnamedCid,
            4 => Self::UnaddressableCid,
            5 => Self::UnnamedGlyph,
            6 => Self::UnnamedTotal,
            7 => Self::WithoutAGlyph,
            8 => Self::ReachingABlankGlyph,
            9 => Self::WithoutAVerticalForm,
            _ => return None,
        })
    }

    /// The name, NUL-terminated for `const char *`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::EmptyMapping => "EmptyMapping\0",
            Self::IncompleteToUnicode => "IncompleteToUnicode\0",
            Self::UnlistedName => "UnlistedName\0",
            Self::UnnamedCid => "UnnamedCid\0",
            Self::UnaddressableCid => "UnaddressableCid\0",
            Self::UnnamedGlyph => "UnnamedGlyph\0",
            Self::UnnamedTotal => "UnnamedTotal\0",
            Self::WithoutAGlyph => "WithoutAGlyph\0",
            Self::ReachingABlankGlyph => "ReachingABlankGlyph\0",
            Self::WithoutAVerticalForm => "WithoutAVerticalForm\0",
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// This count out of one page's shortfall.
    #[must_use]
    pub const fn of(self, shortfall: &pdf_model::content::Shortfall) -> usize {
        match self {
            Self::EmptyMapping => shortfall.unnamed.empty_mapping,
            Self::IncompleteToUnicode => shortfall.unnamed.incomplete_to_unicode,
            Self::UnlistedName => shortfall.unnamed.unlisted_name,
            Self::UnnamedCid => shortfall.unnamed.unnamed_cid,
            Self::UnaddressableCid => shortfall.unnamed.unaddressable_cid,
            Self::UnnamedGlyph => shortfall.unnamed.unnamed_glyph,
            Self::UnnamedTotal => shortfall.unnamed.total(),
            Self::WithoutAGlyph => shortfall.without_a_glyph,
            Self::ReachingABlankGlyph => shortfall.reaching_a_blank_glyph,
            Self::WithoutAVerticalForm => shortfall.without_a_vertical_form,
        }
    }
}

/// Which of a §12.5.6.14 popup window's three strings a caller is asking for.
///
/// The [`TextKind`] idiom one handle over: three strings of one row, so one `which` argument
/// rather than three symbols saying one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum NoteKind {
    /// §12.5.6.2's `/T`: "\[t]he text label that shall be displayed in the title bar".
    Title = 0,
    /// Table 166's `/Contents`: the text in the window.
    Contents = 1,
    /// Table 166's `/M`, as the file spells it — the table makes displaying it in *any* format a
    /// `shall`, so it is not narrowed to §7.9.4's dates on the way out.
    Modified = 2,
}

impl NoteKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Title,
            1 => Self::Contents,
            2 => Self::Modified,
            _ => return None,
        })
    }
}

/// Which of a §14.7 structure element's three strings a caller is asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ElementKind {
    /// §14.7.4's `/S`, after §14.7.3's and §14.8.6.2's role mapping.
    Role = 0,
    /// What a text-to-speech engine would say for this element and no other: §14.9.3's `/Alt`,
    /// else §14.9.5's `/E`, else the text the element's own marked-content sequences produced.
    Name = 1,
    /// §14.9.2's language, where the element or an enclosing one states one.
    Language = 2,
}

impl ElementKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Role,
            1 => Self::Name,
            2 => Self::Language,
            _ => return None,
        })
    }
}

/// Which of a structure element's two rectangles a caller is asking for.
///
/// They are two different kinds of statement and [`viewer_core::AccessibilityNode`] keeps them
/// apart for that reason: one is what the **document says** the element's extent is, and the other
/// is where **this program drew** its text. An element whose content is a picture has the first
/// and not the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum BoxKind {
    /// Table 379's `/BBox` where the element states one, else what §14.8.5.4.3's fallback gives.
    Stated = 0,
    /// The extent of the text this program actually drew for the element.
    Drawn = 1,
}

impl BoxKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Stated,
            1 => Self::Drawn,
            _ => return None,
        })
    }
}

/// Table 384's `/Scope`: which of a table's axes a header cell describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ScopeKind {
    /// `Row`: the cell describes the row it is in.
    Row = 0,
    /// `Column`: the cell describes the column it is in.
    Column = 1,
    /// `Both`.
    Both = 2,
}

/// Table 380's `/TextDecorationType` as it reaches an element's own text.
///
/// An enumeration this ABI answers with, so it has a [`Self::from_code`] for a number a caller
/// meets and this build does not define.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum DecorationKind {
    /// "No text decoration", the entry's default.
    #[default]
    None = 0,
    /// "A line below the text".
    Underline = 1,
    /// "A line above the text".
    Overline = 2,
    /// "A line through the middle of the text".
    LineThrough = 3,
}

/// Whether an element's own text sits raised or lowered off its line: Table 380's
/// `/TextPosition`, or the sign of `/BaselineShift` where no `/TextPosition` is nearer (ADR 2384).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PositionKind {
    /// "Position is neither elevated nor lowered", the entry's default.
    #[default]
    Normal = 0,
    /// "Position is elevated, like for superscript."
    Superscript = 1,
    /// "Position is lowered, like for subscript".
    Subscript = 2,
}

/// Which side of the page a block's lines are aligned to: Table 379's `/TextAlign`, its start and
/// end edges turned into page edges by Table 378's `/WritingMode` (ADR 3191).
///
/// `None` where nothing on the way up states an alignment, although the cell's default is
/// `Start`: the default parameterises a layout process this program does not run, and a heading
/// whose producer stated nothing is not left-aligned text. `None` too for an edge under a vertical
/// writing mode, which no platform's alignment names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AlignmentKind {
    /// Nothing stated, or an edge a vertical writing mode leaves with no page side.
    #[default]
    None = 0,
    /// The page's left edge.
    Left = 1,
    /// The page's right edge.
    Right = 2,
    /// Centred between the start and end edges.
    Center = 3,
    /// Aligned with both edges.
    Justify = 4,
}

/// Table 153's `/View`: how §12.3.5's collection is first presented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum CollectionViewKind {
    /// `D` — "details mode, with all information in the Schema dictionary presented in a
    /// multi-column format". Table 153's default.
    #[default]
    Details = 0,
    /// `T` — "tile mode, with each file in the collection denoted by a small icon".
    Tile = 1,
    /// `H` — "initially hidden", which §7.6.7's unencrypted wrapper requires.
    Hidden = 2,
    /// `C` — present with `/Navigator`'s layout. "\[V]alid only when Navigator is present".
    Navigator = 3,
}

/// §12.3.5.1's four outcomes for `/D`, resolved against the `/EmbeddedFiles` tree.
///
/// A *resolved* answer rather than the entry, because the tree is the document's and a host
/// holding only the dictionary cannot make the decision — see [`viewer_core::Answer::Collection`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum InitialKind {
    /// "\[I]f the D entry is missing or is not a valid byte string, the initial document shall be
    /// the one that contains the collection dictionary."
    #[default]
    Container = 0,
    /// The named embedded file. `quorra_collection_initial` answers the `/EmbeddedFiles` key beside
    /// it, which is what `quorra_extract` takes.
    Embedded = 1,
    /// "\[T]he first item from the list of files": `/D` named something the tree does not have.
    FirstFile = 2,
    /// "\[A]n empty preview window": the tree is empty.
    Empty = 3,
}

/// Table 155's `/Subtype`, which decides both a column's type and where its value comes from.
///
/// Table 160's named layouts: how §12.3.6's navigator presents a collection.
///
/// **Handed over as the document's whole list rather than as one selection**, and that is the
/// clause rather than a preference: "\[w]hen multiple names are provided, an interactive PDF
/// processor should present the first one it is capable of displaying in the order present in the
/// array." What a caller of this library is capable of displaying is the caller's own fact, so the
/// choice is the caller's to make and the list is what it needs to make it — which is the one
/// thing `quorra_collection_view` could not say, because Table 153's `/View C` names the navigator
/// without naming its layout (ADR 1168).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum NavigatorKind {
    /// `D`, "\[c]orresponding to the value of D in the View key" — the details view.
    Details = 0,
    /// `T`, likewise — tile mode.
    Tile = 1,
    /// `H`, likewise — initially hidden.
    Hidden = 2,
    /// `FilmStrip` — "a strip of thumbnails, providing an index to the file attachments".
    FilmStrip = 3,
    /// `FreeForm` — thumbnails "randomly in the view".
    FreeForm = 4,
    /// `Linear` — "a large size preview of one file attachment … alongside the preview the
    /// metadata".
    Linear = 5,
    /// `Tree` — "a tree view, showing the folder structure and the files as leaf nodes".
    Tree = 6,
    /// A custom named layout, whose name `quorra_collection_layout` copies out.
    ///
    /// §12.3.6 says the mechanism "is inherently extensible and allows inclusion of custom named
    /// layouts", so a name outside the table is a document using the extension rather than a
    /// malformed file.
    Custom = 7,
}

impl NavigatorKind {
    /// The kind of one layout, and the name for [`NavigatorKind::Custom`].
    #[must_use]
    pub fn of(layout: &pdf_model::collection::Layout) -> (Self, &str) {
        use pdf_model::collection::{Layout, View};
        match layout {
            Layout::View(View::Details) => (Self::Details, ""),
            Layout::View(View::Tile) => (Self::Tile, ""),
            Layout::View(View::Hidden) => (Self::Hidden, ""),
            // Table 153's `/View C` means "presented by the navigator specified by the Navigator
            // entry", so a `/Layout` naming it again names no layout at all; the table's own list
            // of `/Layout` values has no `C`, which makes this a name outside the table.
            Layout::View(View::Navigator) => (Self::Custom, "C"),
            Layout::FilmStrip => (Self::FilmStrip, ""),
            Layout::FreeForm => (Self::FreeForm, ""),
            Layout::Linear => (Self::Linear, ""),
            Layout::Tree => (Self::Tree, ""),
            Layout::Custom(name) => (Self::Custom, name.as_str()),
        }
    }
}

/// The clause's own two groups: the first three "identify the types of fields in the collection
/// item … dictionary", and the rest "identify the types of file-related fields", whose data is
/// already in the file specification. A caller filling a column asks this to know where to look —
/// which is `quorra_collection_column`'s `in_the_item` out-parameter, stated rather than left to the
/// caller to derive from the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ColumnKind {
    /// `S` — a text field, "stored as a PDF text string".
    Text = 0,
    /// `D` — a date field, "stored as a PDF date string (see 7.9.4)".
    Date = 1,
    /// `N` — a number field, "stored as a PDF number".
    Number = 2,
    /// `F` — the file name, from the file specification's `/UF` or `/F`.
    FileName = 3,
    /// `Desc` — the description, from the file specification's `/Desc`.
    Description = 4,
    /// `ModDate` — from the embedded file parameter dictionary's `/ModDate`.
    ModificationDate = 5,
    /// `CreationDate` — from the same dictionary.
    CreationDate = 6,
    /// `Size` — from the same dictionary.
    Size = 7,
    /// `CompressedSize` — PDF 2.0, from the embedded file stream's `/Length`.
    CompressedSize = 8,
    /// A subtype this standard does not define.
    ///
    /// The name the file wrote is still reachable: `quorra_collection_column_text` answers it under
    /// `QUORRA_COLUMN_SUBTYPE`. A number this build cannot name and a name a caller cannot read
    /// would be trap 5's silent fallback in a header.
    Other = 9,
}

/// Which of a collection column's three strings a caller is asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ColumnTextKind {
    /// Table 155's `/N`, "\[t]he textual field name that shall be presented to the user".
    Name = 0,
    /// The `/Schema` key this column is under, which is what §7.11.6's collection item addresses
    /// its values by.
    Key = 1,
    /// Table 155's `/Subtype` as the file spells it, which is the whole of what
    /// [`ColumnKind::Other`] leaves to say.
    Subtype = 2,
}

impl ColumnTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Name,
            1 => Self::Key,
            2 => Self::Subtype,
            _ => return None,
        })
    }
}

/// Which of a §12.3.5.2 folder's two strings a caller is asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum FolderTextKind {
    /// `/Name`, the folder's name.
    Name = 0,
    /// `/Desc`, "\[a] text description associated with this folder".
    Description = 1,
}

impl FolderTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Name,
            1 => Self::Description,
            _ => return None,
        })
    }
}

impl DirectionKind {
    /// The direction `pdf-model` read.
    #[must_use]
    pub const fn of(direction: pdf_model::viewer_preferences::Direction) -> Self {
        match direction {
            pdf_model::viewer_preferences::Direction::LeftToRight => Self::LeftToRight,
            pdf_model::viewer_preferences::Direction::RightToLeft => Self::RightToLeft,
        }
    }
}

impl BoundaryKind {
    /// The boundary `pdf-model` read.
    #[must_use]
    pub const fn of(boundary: pdf_model::page::Boundary) -> Self {
        match boundary {
            pdf_model::page::Boundary::Media => Self::Media,
            pdf_model::page::Boundary::Crop => Self::Crop,
            pdf_model::page::Boundary::Bleed => Self::Bleed,
            pdf_model::page::Boundary::Trim => Self::Trim,
            pdf_model::page::Boundary::Art => Self::Art,
        }
    }
}

impl PrintScalingKind {
    /// The option `pdf-model` read.
    #[must_use]
    pub const fn of(scaling: pdf_model::viewer_preferences::PrintScaling) -> Self {
        match scaling {
            pdf_model::viewer_preferences::PrintScaling::AppDefault => Self::AppDefault,
            pdf_model::viewer_preferences::PrintScaling::NoScaling => Self::NoScaling,
        }
    }
}

impl DuplexKind {
    /// The option `pdf-model` read.
    #[must_use]
    pub const fn of(duplex: pdf_model::viewer_preferences::Duplex) -> Self {
        match duplex {
            pdf_model::viewer_preferences::Duplex::Simplex => Self::Simplex,
            pdf_model::viewer_preferences::Duplex::FlipShortEdge => Self::FlipShortEdge,
            pdf_model::viewer_preferences::Duplex::FlipLongEdge => Self::FlipLongEdge,
        }
    }
}

impl ScopeKind {
    /// The scope `pdf-model` read.
    #[must_use]
    pub const fn of(scope: pdf_model::structure::HeaderScope) -> Self {
        match scope {
            pdf_model::structure::HeaderScope::Row => Self::Row,
            pdf_model::structure::HeaderScope::Column => Self::Column,
            pdf_model::structure::HeaderScope::Both => Self::Both,
        }
    }
}

impl DecorationKind {
    /// The decoration `viewer-core`'s walk resolved.
    #[must_use]
    pub const fn of(decoration: pdf_model::structure::TextDecoration) -> Self {
        match decoration {
            pdf_model::structure::TextDecoration::None => Self::None,
            pdf_model::structure::TextDecoration::Underline => Self::Underline,
            pdf_model::structure::TextDecoration::Overline => Self::Overline,
            pdf_model::structure::TextDecoration::LineThrough => Self::LineThrough,
        }
    }

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Underline,
            2 => Self::Overline,
            3 => Self::LineThrough,
            _ => return None,
        })
    }
}

impl AlignmentKind {
    /// The alignment `viewer-core`'s walk resolved.
    #[must_use]
    pub const fn of(alignment: Option<viewer_core::LineAlignment>) -> Self {
        match alignment {
            None => Self::None,
            Some(viewer_core::LineAlignment::Left) => Self::Left,
            Some(viewer_core::LineAlignment::Right) => Self::Right,
            Some(viewer_core::LineAlignment::Center) => Self::Center,
            Some(viewer_core::LineAlignment::Justify) => Self::Justify,
        }
    }

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Left,
            2 => Self::Right,
            3 => Self::Center,
            4 => Self::Justify,
            _ => return None,
        })
    }
}

impl PositionKind {
    /// The position `viewer-core`'s walk resolved.
    #[must_use]
    pub const fn of(position: pdf_model::structure::TextPosition) -> Self {
        match position {
            pdf_model::structure::TextPosition::Normal => Self::Normal,
            pdf_model::structure::TextPosition::Sup => Self::Superscript,
            pdf_model::structure::TextPosition::Sub => Self::Subscript,
        }
    }

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Normal,
            1 => Self::Superscript,
            2 => Self::Subscript,
            _ => return None,
        })
    }
}

impl CollectionViewKind {
    /// The view `pdf-model` read.
    #[must_use]
    pub const fn of(view: pdf_model::collection::View) -> Self {
        match view {
            pdf_model::collection::View::Details => Self::Details,
            pdf_model::collection::View::Tile => Self::Tile,
            pdf_model::collection::View::Hidden => Self::Hidden,
            pdf_model::collection::View::Navigator => Self::Navigator,
        }
    }
}

impl InitialKind {
    /// Which of §12.3.5.1's four outcomes `viewer-core` resolved, and the key where there is one.
    #[must_use]
    pub fn of(initial: &pdf_model::collection::Initial) -> (Self, &str) {
        match initial {
            pdf_model::collection::Initial::Container => (Self::Container, ""),
            pdf_model::collection::Initial::Embedded(name) => (Self::Embedded, name.as_str()),
            pdf_model::collection::Initial::FirstFile => (Self::FirstFile, ""),
            pdf_model::collection::Initial::Empty => (Self::Empty, ""),
        }
    }
}

impl ColumnKind {
    /// Which of Table 155's subtypes this is, and the name the file wrote for one it does not
    /// define.
    #[must_use]
    pub fn of(kind: &pdf_model::collection::FieldKind) -> (Self, &str) {
        match kind {
            pdf_model::collection::FieldKind::Text => (Self::Text, "S"),
            pdf_model::collection::FieldKind::Date => (Self::Date, "D"),
            pdf_model::collection::FieldKind::Number => (Self::Number, "N"),
            pdf_model::collection::FieldKind::FileName => (Self::FileName, "F"),
            pdf_model::collection::FieldKind::Description => (Self::Description, "Desc"),
            pdf_model::collection::FieldKind::ModificationDate => {
                (Self::ModificationDate, "ModDate")
            }
            pdf_model::collection::FieldKind::CreationDate => (Self::CreationDate, "CreationDate"),
            pdf_model::collection::FieldKind::Size => (Self::Size, "Size"),
            pdf_model::collection::FieldKind::CompressedSize => {
                (Self::CompressedSize, "CompressedSize")
            }
            pdf_model::collection::FieldKind::Other(name) => (Self::Other, name.as_str()),
        }
    }
}

/// What a caller does with a page past [`viewer_core::MAX_PIXELS`], as `quorra_oversize` takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum OversizeKind {
    /// Refused by name, once for each magnification. The default.
    Refused = 0,
    /// Asked for whole and answered `quorra_render_ready_listed`; the caller draws windows of it.
    Listed = 1,
}

impl OversizeKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Refused,
            1 => Self::Listed,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn oversize(self) -> viewer_core::Oversize {
        match self {
            Self::Refused => viewer_core::Oversize::Refused,
            Self::Listed => viewer_core::Oversize::Listed,
        }
    }
}

/// Which request `quorra_respond`'s bytes answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AnsweredKind {
    /// §12.7.6.2's submission.
    Submission = 0,
    /// An import named by an absolute URI, which the caller fetched.
    Import = 1,
}

impl AnsweredKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Submission,
            1 => Self::Import,
            _ => return None,
        })
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn answered(self) -> viewer_core::Answered {
        match self {
            Self::Submission => viewer_core::Answered::Submission,
            Self::Import => viewer_core::Answered::Import,
        }
    }
}

/// §12.7.8's form data as an answer arrives in it: taken by `quorra_respond` and answered by
/// `quorra_data_format_of_media_type` and `quorra_data_format_of_name`, so it has both conversions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum DataFormatKind {
    /// §12.7.8's Forms Data Format.
    Fdf = 0,
    /// ISO 19444-1's XML spelling of the same data.
    Xfdf = 1,
    /// Anything else, which §12.7.6.4 permits and this library reads none of.
    Other = 2,
}

impl DataFormatKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Fdf,
            1 => Self::Xfdf,
            2 => Self::Other,
            _ => return None,
        })
    }

    /// Which kind a format is; exhaustive, so a fourth format fails to compile here.
    #[must_use]
    pub const fn of(format: pdf_model::action::DataFormat) -> Self {
        match format {
            pdf_model::action::DataFormat::Fdf => Self::Fdf,
            pdf_model::action::DataFormat::Xfdf => Self::Xfdf,
            pdf_model::action::DataFormat::Other => Self::Other,
        }
    }

    /// What `pdf-model` calls it.
    #[must_use]
    pub const fn format(self) -> pdf_model::action::DataFormat {
        match self {
            Self::Fdf => pdf_model::action::DataFormat::Fdf,
            Self::Xfdf => pdf_model::action::DataFormat::Xfdf,
            Self::Other => pdf_model::action::DataFormat::Other,
        }
    }
}

/// Table 240 bit 4, as `quorra_event_submit` answers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum MethodKind {
    /// An HTTP GET: the form data is in the URL's query and the body is empty.
    Get = 0,
    /// An HTTP POST: the form data is the body.
    Post = 1,
}

impl MethodKind {
    /// Which kind a method is; exhaustive, so a third fails to compile here.
    #[must_use]
    pub const fn of(method: pdf_model::submission::Method) -> Self {
        match method {
            pdf_model::submission::Method::Get => Self::Get,
            pdf_model::submission::Method::Post => Self::Post,
        }
    }
}

/// The reader's level for a document's scripts, as `quorra_scripts` takes it: `viewer_host`'s four,
/// in [`viewer_host::Scripts::ALL`]'s order (ADR 2061).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ScriptsKind {
    /// No runner and no process. The default.
    Off = 0,
    /// One question per document before its first script runs.
    Ask = 1,
    /// Scripts run, and each run is said.
    Warn = 2,
    /// Scripts run.
    On = 3,
}

impl ScriptsKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Off,
            1 => Self::Ask,
            2 => Self::Warn,
            3 => Self::On,
            _ => return None,
        })
    }

    /// What `viewer-host` calls it.
    #[must_use]
    pub const fn level(self) -> viewer_host::Scripts {
        match self {
            Self::Off => viewer_host::Scripts::Off,
            Self::Ask => viewer_host::Scripts::Ask,
            Self::Warn => viewer_host::Scripts::Warn,
            Self::On => viewer_host::Scripts::On,
        }
    }
}

/// Which of the two questions a script put, as `quorra_event_script_question` answers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ScriptQuestionKind {
    /// `app.alert`.
    Alert = 0,
    /// `app.response`.
    Response = 1,
}

/// Which of a script question's strings `quorra_event_script_text` copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ScriptTextKind {
    /// An alert's message, or a response's question.
    Message = 0,
    /// The script's own title for the dialogue.
    Title = 1,
    /// The text a response's entry starts with.
    Default = 2,
    /// The label beside a response's entry.
    Label = 3,
}

impl ScriptTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Message,
            1 => Self::Title,
            2 => Self::Default,
            3 => Self::Label,
            _ => return None,
        })
    }
}

/// `app.alert`'s `nIcon`, in Adobe's own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AlertIconKind {
    /// 0, and the default.
    Error = 0,
    /// 1.
    Warning = 1,
    /// 2.
    Question = 2,
    /// 3.
    Status = 3,
}

impl AlertIconKind {
    /// Which kind an icon is; exhaustive, so a fifth fails to compile here.
    #[must_use]
    pub const fn of(icon: viewer_core::AlertIcon) -> Self {
        match icon {
            viewer_core::AlertIcon::Error => Self::Error,
            viewer_core::AlertIcon::Warning => Self::Warning,
            viewer_core::AlertIcon::Question => Self::Question,
            viewer_core::AlertIcon::Status => Self::Status,
        }
    }
}

/// `app.alert`'s `nType`, in Adobe's own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AlertButtonsKind {
    /// 0: OK, and the default.
    Ok = 0,
    /// 1: OK and Cancel.
    OkCancel = 1,
    /// 2: Yes and No.
    YesNo = 2,
    /// 3: Yes, No and Cancel.
    YesNoCancel = 3,
}

impl AlertButtonsKind {
    /// Which kind a set is; exhaustive, so a fifth fails to compile here.
    #[must_use]
    pub const fn of(buttons: viewer_core::AlertButtons) -> Self {
        match buttons {
            viewer_core::AlertButtons::Ok => Self::Ok,
            viewer_core::AlertButtons::OkCancel => Self::OkCancel,
            viewer_core::AlertButtons::YesNo => Self::YesNo,
            viewer_core::AlertButtons::YesNoCancel => Self::YesNoCancel,
        }
    }
}

/// One `app.alert` button, in the numbers that function returns: answered by
/// `quorra_event_script_question` and taken by `quorra_answer_script`, so it has both conversions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AlertButtonKind {
    /// OK: 1.
    Ok = 1,
    /// Cancel: 2.
    Cancel = 2,
    /// No: 3.
    No = 3,
    /// Yes: 4.
    Yes = 4,
}

impl AlertButtonKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            1 => Self::Ok,
            2 => Self::Cancel,
            3 => Self::No,
            4 => Self::Yes,
            _ => return None,
        })
    }

    /// Which kind a button is; exhaustive, so a fifth fails to compile here.
    #[must_use]
    pub const fn of(button: viewer_core::AlertButton) -> Self {
        match button {
            viewer_core::AlertButton::Ok => Self::Ok,
            viewer_core::AlertButton::Cancel => Self::Cancel,
            viewer_core::AlertButton::No => Self::No,
            viewer_core::AlertButton::Yes => Self::Yes,
        }
    }

    /// What `viewer-core` calls it.
    #[must_use]
    pub const fn button(self) -> viewer_core::AlertButton {
        match self {
            Self::Ok => viewer_core::AlertButton::Ok,
            Self::Cancel => viewer_core::AlertButton::Cancel,
            Self::No => viewer_core::AlertButton::No,
            Self::Yes => viewer_core::AlertButton::Yes,
        }
    }
}

/// How a person answered a script's question, as `quorra_answer_script` takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ScriptAnswerKind {
    /// An alert's button.
    Pressed = 0,
    /// A response's text, or its cancel.
    Typed = 1,
    /// The caller has no dialogue to put the question on.
    Unanswerable = 2,
}

impl ScriptAnswerKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Pressed,
            1 => Self::Typed,
            2 => Self::Unanswerable,
            _ => return None,
        })
    }
}

/// Which of the reader's decisions `quorra_settings_set` sets: `viewer_host::policy::Policy`'s
/// acts a document asks of this machine (RFC 0010 section 5, ADR 2120).
///
/// The restrictions are not among them: they cross as `QUORRA_RESTRICTED_*` and
/// `QUORRA_RESTRICT_*`, which `quorra_settings_restrict` takes as `quorra_restrict_operation` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PolicyKind {
    /// §12.6.4.8's URI handed to another program.
    Links = 0,
    /// §12.6.4.3's other PDF file opened beside this one.
    RemoteDocuments = 1,
    /// §O.2.1's `ef` opened as a document.
    EmbeddedDocuments = 2,
    /// §12.7.6.2's form, or a fetched `fdf`, sent to a server.
    Submissions = 3,
    /// A document's scripts run.
    Scripts = 4,
    /// §10.8.3's separation simulation: `QUORRA_LEVEL_REFUSE` for off, `QUORRA_LEVEL_PROCEED` for on.
    Separations = 5,
    /// §12.6.4.6's non-PDF document handed to the machine's handler.
    LaunchedDocuments = 6,
    /// Clause 13's media file handed to this machine's player (ADR 3201).
    MediaFiles = 7,
    /// §12.7.6.4's import of a file beside the document (ADR 3991).
    ImportData = 8,
    /// Table 29's `/PageMode /FullScreen` obeyed (ADR 3991).
    FullScreen = 9,
    /// A print job one of whose pages would leave out a mark, held before its first page (ADRs
    /// 4797, 4829).
    PrintLosses = 10,
}

impl PolicyKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Links,
            1 => Self::RemoteDocuments,
            2 => Self::EmbeddedDocuments,
            3 => Self::Submissions,
            4 => Self::Scripts,
            5 => Self::Separations,
            6 => Self::LaunchedDocuments,
            7 => Self::MediaFiles,
            8 => Self::ImportData,
            9 => Self::FullScreen,
            10 => Self::PrintLosses,
            _ => return None,
        })
    }

    /// What `viewer-host` calls it.
    #[must_use]
    pub const fn policy(self) -> viewer_host::policy::Policy {
        use viewer_host::policy::Policy;
        match self {
            Self::Links => Policy::Links,
            Self::RemoteDocuments => Policy::RemoteDocuments,
            Self::EmbeddedDocuments => Policy::EmbeddedDocuments,
            Self::Submissions => Policy::Submissions,
            Self::Scripts => Policy::Scripts,
            Self::Separations => Policy::Separations,
            Self::LaunchedDocuments => Policy::LaunchedDocuments,
            Self::MediaFiles => Policy::MediaFiles,
            Self::ImportData => Policy::ImportData,
            Self::FullScreen => Policy::FullScreen,
            Self::PrintLosses => Policy::PrintLosses,
        }
    }
}

/// A level on the scale `quorra_settings_set`'s policies share, least permissive first: each
/// policy's own four words in their order, so `QUORRA_SCRIPTS_*` are the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum LevelKind {
    /// The act is not done, and said.
    Refuse = 0,
    /// The act is put to the person first.
    Ask = 1,
    /// The act is done, and said afterwards.
    Warn = 2,
    /// The act is done.
    Proceed = 3,
}

impl LevelKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Refuse,
            1 => Self::Ask,
            2 => Self::Warn,
            3 => Self::Proceed,
            _ => return None,
        })
    }

    /// What `viewer-host` calls it.
    #[must_use]
    pub const fn level(self) -> viewer_host::policy::Level {
        use viewer_host::policy::Level;
        match self {
            Self::Refuse => Level::Refuse,
            Self::Ask => Level::Ask,
            Self::Warn => Level::Warn,
            Self::Proceed => Level::Proceed,
        }
    }
}

/// Which of the reader's words with a value `quorra_settings_reader` states:
/// `viewer_host::policy::ReaderWord`'s first ten (ADR 2156); its eleventh, `Proxy`, has no kind here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ReaderKind {
    /// `--trust-anchors`: a directory of PEM or DER certificates, §12.8.1's third question.
    TrustAnchors = 0,
    /// `--reference-files`: a directory of PDF files, §8.10.4's target documents.
    ReferenceFiles = 1,
    /// `--reader-name`: one more of Table 100's `Ind`.
    Name = 2,
    /// `--reader-title`: one more of Table 100's `Ttl`.
    Title = 3,
    /// `--reader-organisation`: one more of Table 100's `Org`.
    Organisation = 4,
    /// `--interface-language`: §8.11.4.4's `Language` category, replacing one stated before.
    Language = 5,
    /// `--recipient-certificate`: the certificate §7.6.5.1's match looks for (ADR 2822).
    RecipientCertificate = 6,
    /// `--recipient-key`: the private key that belongs to it.
    RecipientKey = 7,
    /// `--annotation-author`: Table 172's `/T` on the annotations the reader adds, replacing one
    /// stated before; unset by default (ADR 4175).
    AnnotationAuthor = 8,
    /// `--document-memo`: what each open document may keep of the images and profiles it read,
    /// in whole mebibytes, `0` for none (ADR 4171).
    DocumentMemo = 9,
}

impl ReaderKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::TrustAnchors,
            1 => Self::ReferenceFiles,
            2 => Self::Name,
            3 => Self::Title,
            4 => Self::Organisation,
            5 => Self::Language,
            6 => Self::RecipientCertificate,
            7 => Self::RecipientKey,
            8 => Self::AnnotationAuthor,
            9 => Self::DocumentMemo,
            _ => return None,
        })
    }

    /// What `viewer-host` calls it.
    #[must_use]
    pub const fn word(self) -> viewer_host::policy::ReaderWord {
        use viewer_host::policy::ReaderWord;
        match self {
            Self::TrustAnchors => ReaderWord::TrustAnchors,
            Self::ReferenceFiles => ReaderWord::ReferenceFiles,
            Self::Name => ReaderWord::Name,
            Self::Title => ReaderWord::Title,
            Self::Organisation => ReaderWord::Organisation,
            Self::Language => ReaderWord::Language,
            Self::RecipientCertificate => ReaderWord::RecipientCertificate,
            Self::RecipientKey => ReaderWord::RecipientKey,
            Self::AnnotationAuthor => ReaderWord::AnnotationAuthor,
            Self::DocumentMemo => ReaderWord::DocumentMemo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ControlKind, EventKind, FocusKind, MarkupKind, PageTargetKind, PixelFormat, PointerKind,
        RowKind, TextKind, ZoomKind,
    };

    /// The count the header states is the count this enumeration has.
    ///
    /// **The one assertion this whole design rests on.** `quorra_abi_check` compares a caller's
    /// `QUORRA_EVENT_KIND_COUNT` against `EventKind::COUNT`, so a kind added without moving the
    /// constant would leave every C caller believing it was up to date. `from_code` walking off
    /// the end is what catches it.
    #[test]
    fn the_kind_count_is_the_number_of_kinds() {
        for code in 0..EventKind::COUNT {
            assert!(
                EventKind::from_code(code).is_some(),
                "{code} is below the count and names nothing"
            );
        }
        assert!(
            EventKind::from_code(EventKind::COUNT).is_none(),
            "the count is one past the last kind"
        );
    }

    /// Every kind's number round-trips, and every name is NUL-terminated exactly once.
    #[test]
    fn every_kind_answers_to_its_own_number_and_carries_a_name() {
        for code in 0..EventKind::COUNT {
            let kind = EventKind::from_code(code).expect("checked above");
            assert_eq!(kind.code(), code);
            let name = kind.name();
            assert_eq!(name.matches('\0').count(), 1, "{name:?}");
            assert!(name.ends_with('\0'), "{name:?}");
        }
    }

    /// The other three enumerations round-trip too, which is what a header can be checked against.
    #[test]
    fn the_argument_enumerations_answer_to_their_own_numbers() {
        for code in 0..6 {
            assert_eq!(
                PageTargetKind::from_code(code).map(|kind| kind as u32),
                Some(code)
            );
            assert_eq!(
                ZoomKind::from_code(code).map(|kind| kind as u32),
                Some(code)
            );
        }
        assert!(PageTargetKind::from_code(6).is_none());
        assert!(ZoomKind::from_code(6).is_none());
        assert_eq!(PixelFormat::of(pdf_render::RasterFormat::Rgba8).code(), 0);
    }

    /// The enumerations of ADR 0346 round-trip too.
    ///
    /// The same property `the_argument_enumerations_answer_to_their_own_numbers` asserts, extended
    /// to the ones that arrived with the pointer, the form and the two panels: a number is the ABI,
    /// so a `from_code` that disagreed with a discriminant would be a caller acting on the wrong
    /// variant with nothing to say so.
    #[test]
    fn the_enumerations_that_came_with_the_form_and_the_pointer_round_trip() {
        for code in 0..4 {
            assert_eq!(
                PointerKind::from_code(code).map(|kind| kind as u32),
                Some(code)
            );
            assert_eq!(
                MarkupKind::from_code(code).map(|kind| kind as u32),
                Some(code)
            );
            assert_eq!(RowKind::from_code(code).map(RowKind::code), Some(code));
        }
        assert!(PointerKind::from_code(4).is_none());
        assert!(MarkupKind::from_code(4).is_none());
        assert!(FocusKind::from_code(3).is_none());
        assert!(TextKind::from_code(5).is_none());
        for code in 0..ControlKind::COUNT {
            let kind = ControlKind::from_code(code).expect("below the count");
            assert_eq!(kind.code(), code);
            assert_eq!(kind.name().matches('\0').count(), 1);
        }
        assert!(ControlKind::from_code(ControlKind::COUNT).is_none());
        for code in 0..RowKind::COUNT {
            let kind = RowKind::from_code(code).expect("below the count");
            assert_eq!(kind.name().matches('\0').count(), 1);
        }
        assert!(RowKind::from_code(RowKind::COUNT).is_none());
    }

    /// A page index that does not fit `usize` is refused rather than wrapped.
    #[test]
    fn a_negative_page_index_is_not_a_page() {
        assert!(PageTargetKind::Index.target(-1).is_none());
        assert!(PageTargetKind::Index.target(3).is_some());
        // A relative target is signed by design, so the same number is fine there.
        assert!(PageTargetKind::Relative.target(-1).is_some());
        // And the four that carry nothing ignore the argument rather than refusing it.
        assert!(PageTargetKind::Next.target(-99).is_some());
    }
}

/// What `quorra_print_hold` decided a job does with its losses: `QUORRA_PRINT_HOLD_*` (ADR 4797).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PrintHoldKind {
    /// Draw and spool the job.
    Print = 0,
    /// Put the question, and draw the job on its first answer.
    Ask = 1,
    /// Spool nothing.
    Refuse = 2,
}

/// One part of that decision, for `quorra_print_held`: `QUORRA_PRINT_HELD_*` (ADR 4797).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum PrintHeldKind {
    /// The warning a job prints with, or the refusal.
    Said = 0,
    /// The question: its marks counted by kind, the ones a person would act on by name.
    Reasons = 1,
    /// The question's level and what its two answers do.
    Choice = 2,
    /// What a window says where the person declined.
    Declined = 3,
    /// The question's window title.
    Title = 4,
    /// Every one of the question's marks, a line each with its page and object (ADR 10656).
    Each = 5,
}

/// One of a question's labels, for `quorra_owed_question_label`: `QUORRA_QUESTION_LABEL_*`
/// (ADR 9793).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum QuestionLabelKind {
    /// What the dialogue is called.
    Title = 0,
    /// The button that does what is asked about.
    GoAhead = 1,
    /// The button that leaves it undone.
    DoNot = 2,
    /// The button that does something else in its place; empty for a question that has none (ADR
    /// 11520).
    Instead = 3,
}

impl QuestionLabelKind {
    /// The label a number names, or `None` for a number that names none.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Title,
            1 => Self::GoAhead,
            2 => Self::DoNot,
            3 => Self::Instead,
            _ => return None,
        })
    }
}

impl PrintHeldKind {
    /// The part a number names, or `None` for a number that names none.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Said,
            1 => Self::Reasons,
            2 => Self::Choice,
            3 => Self::Declined,
            4 => Self::Title,
            5 => Self::Each,
            _ => return None,
        })
    }
}
