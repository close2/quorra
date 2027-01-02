//! What a key press means, crossed to C: `viewer_host::keys`' table under numbers a header can
//! state (RFC 0010 step N1, ADR 2072).
//!
//! # Why the table crosses rather than being copied
//!
//! Three windowed hosts with three key tables disagreed about the arrows, about `f` and about
//! Escape until ADR 0526 put the table in `viewer-host` and had each host supply only the
//! translation of its toolkit's key. A C caller is the fourth host, and a .NET window re-writing
//! [`viewer_host::meaning`] in C# would be the copy `doc/todo/30` warns of. So the caller translates
//! its key into a `QUORRA_KEY_*` and asks; what it is handed back is the press already acted on
//! where acting needs nothing of the window, and a `QUORRA_ACT_*` where it does.
//! What a press comes to is [`viewer_host::decide`]'s, the one function the three windows ask as
//! well, so the focused push-button, the markup's sentence and the table are decided once
//! (ADR 2092).
//!
//! # The numbers are this ABI's, written out
//!
//! [`KeyKind`] and [`ActKind`] number `viewer_host::Key` and `viewer_host::WindowAct` explicitly
//! rather than by position in [`viewer_host::Key::ALL`]: that list is `viewer-host`'s to order, and
//! a key inserted in its middle would renumber every key after it under a caller already compiled.
//! A new number is appended. Both conversions from `viewer-host`'s values are exhaustive matches
//! with no catch-all arm, so a key or an act added there fails to compile here — the mechanism
//! `doc/ui-boundary.md` prefers, in the one crate where the C side cannot have it.
//!
//! # The modifier is named by its role
//!
//! `command` is the platform's command modifier: Control on Windows and Linux, Command on macOS
//! (RFC 0010 section 5). [`viewer_host::Modifiers::ctrl`] is that role under the name of the key
//! that plays it on two of three platforms, and `quorra_keys` already names it `modifier` for
//! Adobe's `event.modifier`.

use viewer_host::{Key, WindowAct};

/// The system whose own chords this library answers: the one it is built for where a C caller has
/// a window there, and otherwise the chords most programs share.
pub(crate) const SYSTEM: viewer_host::System = if cfg!(windows) {
    viewer_host::System::Windows
} else {
    viewer_host::System::Plain
};

/// A key this program binds, as a C caller names it: `QUORRA_KEY_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum KeyKind {
    /// The letter `a`.
    A = 0,
    /// The letter `c`.
    C = 1,
    /// The letter `f`.
    F = 2,
    /// The letter `h`.
    H = 3,
    /// The letter `k`.
    K = 4,
    /// The letter `l`.
    L = 5,
    /// The letter `m`.
    M = 6,
    /// The letter `o`.
    O = 7,
    /// The letter `p`.
    P = 8,
    /// The letter `r`.
    R = 9,
    /// The letter `s`.
    S = 10,
    /// The letter `t`.
    T = 11,
    /// The letter `w`.
    W = 12,
    /// The letter `y`.
    Y = 13,
    /// The letter `z`.
    Z = 14,
    /// The digit `0`.
    Zero = 15,
    /// `+`.
    Plus = 16,
    /// `-`.
    Minus = 17,
    /// `=`.
    Equals = 18,
    /// `/`.
    Slash = 19,
    /// `?`.
    Question = 20,
    /// Escape.
    Escape = 21,
    /// Tab.
    Tab = 22,
    /// The space bar.
    Space = 23,
    /// Enter, or Return.
    Enter = 24,
    /// Home.
    Home = 25,
    /// End.
    End = 26,
    /// The Left arrow.
    Left = 27,
    /// The Right arrow.
    Right = 28,
    /// The Up arrow.
    Up = 29,
    /// The Down arrow.
    Down = 30,
    /// Page Up.
    PageUp = 31,
    /// Page Down.
    PageDown = 32,
    /// The letter `b`. Numbered after the rest rather than in its alphabetical place, so that no
    /// number a caller already passes changes its meaning (ADR 2440).
    B = 33,
    /// The letter `e`: an annotation taken hold of (ADR 8389). Numbered after the rest, for
    /// [`Self::B`]'s reason.
    E = 34,
    /// Delete: the held annotation deleted (ADR 8389); with Control, an attached file removed
    /// (ADR 8887).
    Delete = 35,
    /// The letter `d`: with Control, a file attached (ADR 8887). Numbered after the rest, for
    /// [`Self::B`]'s reason.
    D = 36,
    /// The letter `g`: with Control, the search again.
    G = 37,
    /// The letter `u`: the words selected underlined.
    U = 38,
    /// The digit `1`.
    One = 39,
    /// The digit `2`.
    Two = 40,
    /// The digit `9`.
    Nine = 41,
    /// `,`.
    Comma = 42,
    /// F3.
    F3 = 43,
    /// F4.
    F4 = 44,
    /// F5.
    F5 = 45,
    /// F7.
    F7 = 46,
    /// F9.
    F9 = 47,
    /// The letter `q`, bound with Alt.
    Q = 48,
    /// `n`.
    N = 49,
    /// The letter `j`.
    J = 50,
    /// The letter `v`: held, the document as it was signed ([`crate::Window::let_go`]).
    V = 51,
    /// The letter X: with Control, the pages chosen in the list are cut.
    X = 52,
}

impl KeyKind {
    /// How many keys this build binds: `QUORRA_KEY_COUNT`.
    ///
    /// Not part of `quorra_abi_check`, for `QUORRA_CONTROL_KIND_COUNT`'s reason: a key is a number
    /// the caller passes, and one this build does not define is refused by name. What the count is
    /// for is the other direction — a caller held to translating every key the library binds, as
    /// each window is held to [`Key::ALL`].
    pub const COUNT: u32 = 53;

    /// The number `viewer-host`'s key has here. Exhaustive with no catch-all arm.
    #[must_use]
    pub const fn of(key: Key) -> Self {
        match key {
            Key::A => Self::A,
            Key::C => Self::C,
            Key::F => Self::F,
            Key::H => Self::H,
            Key::K => Self::K,
            Key::L => Self::L,
            Key::M => Self::M,
            Key::O => Self::O,
            Key::P => Self::P,
            Key::R => Self::R,
            Key::S => Self::S,
            Key::T => Self::T,
            Key::W => Self::W,
            Key::Y => Self::Y,
            Key::Z => Self::Z,
            Key::Zero => Self::Zero,
            Key::Plus => Self::Plus,
            Key::Minus => Self::Minus,
            Key::Equals => Self::Equals,
            Key::Slash => Self::Slash,
            Key::Question => Self::Question,
            Key::Escape => Self::Escape,
            Key::Tab => Self::Tab,
            Key::Space => Self::Space,
            Key::Enter => Self::Enter,
            Key::Home => Self::Home,
            Key::End => Self::End,
            Key::Left => Self::Left,
            Key::Right => Self::Right,
            Key::Up => Self::Up,
            Key::Down => Self::Down,
            Key::PageUp => Self::PageUp,
            Key::PageDown => Self::PageDown,
            Key::B => Self::B,
            Key::E => Self::E,
            Key::Delete => Self::Delete,
            Key::D => Self::D,
            Key::G => Self::G,
            Key::U => Self::U,
            Key::One => Self::One,
            Key::Two => Self::Two,
            Key::Nine => Self::Nine,
            Key::Comma => Self::Comma,
            Key::F3 => Self::F3,
            Key::F4 => Self::F4,
            Key::F5 => Self::F5,
            Key::F7 => Self::F7,
            Key::F9 => Self::F9,
            Key::Q => Self::Q,
            Key::N => Self::N,
            Key::J => Self::J,
            Key::V => Self::V,
            Key::X => Self::X,
        }
    }

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::A,
            1 => Self::C,
            2 => Self::F,
            3 => Self::H,
            4 => Self::K,
            5 => Self::L,
            6 => Self::M,
            7 => Self::O,
            8 => Self::P,
            9 => Self::R,
            10 => Self::S,
            11 => Self::T,
            12 => Self::W,
            13 => Self::Y,
            14 => Self::Z,
            15 => Self::Zero,
            16 => Self::Plus,
            17 => Self::Minus,
            18 => Self::Equals,
            19 => Self::Slash,
            20 => Self::Question,
            21 => Self::Escape,
            22 => Self::Tab,
            23 => Self::Space,
            24 => Self::Enter,
            25 => Self::Home,
            26 => Self::End,
            27 => Self::Left,
            28 => Self::Right,
            29 => Self::Up,
            30 => Self::Down,
            31 => Self::PageUp,
            32 => Self::PageDown,
            33 => Self::B,
            34 => Self::E,
            35 => Self::Delete,
            36 => Self::D,
            37 => Self::G,
            38 => Self::U,
            39 => Self::One,
            40 => Self::Two,
            41 => Self::Nine,
            42 => Self::Comma,
            43 => Self::F3,
            44 => Self::F4,
            45 => Self::F5,
            46 => Self::F7,
            47 => Self::F9,
            48 => Self::Q,
            49 => Self::N,
            50 => Self::J,
            51 => Self::V,
            52 => Self::X,
            _ => return None,
        })
    }

    /// What `viewer-host` calls it.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            Self::A => Key::A,
            Self::C => Key::C,
            Self::F => Key::F,
            Self::H => Key::H,
            Self::K => Key::K,
            Self::L => Key::L,
            Self::M => Key::M,
            Self::O => Key::O,
            Self::P => Key::P,
            Self::R => Key::R,
            Self::S => Key::S,
            Self::T => Key::T,
            Self::W => Key::W,
            Self::Y => Key::Y,
            Self::Z => Key::Z,
            Self::Zero => Key::Zero,
            Self::Plus => Key::Plus,
            Self::Minus => Key::Minus,
            Self::Equals => Key::Equals,
            Self::Slash => Key::Slash,
            Self::Question => Key::Question,
            Self::Escape => Key::Escape,
            Self::Tab => Key::Tab,
            Self::Space => Key::Space,
            Self::Enter => Key::Enter,
            Self::Home => Key::Home,
            Self::End => Key::End,
            Self::Left => Key::Left,
            Self::Right => Key::Right,
            Self::Up => Key::Up,
            Self::Down => Key::Down,
            Self::PageUp => Key::PageUp,
            Self::PageDown => Key::PageDown,
            Self::B => Key::B,
            Self::E => Key::E,
            Self::Delete => Key::Delete,
            Self::D => Key::D,
            Self::G => Key::G,
            Self::U => Key::U,
            Self::One => Key::One,
            Self::Two => Key::Two,
            Self::Nine => Key::Nine,
            Self::Comma => Key::Comma,
            Self::F3 => Key::F3,
            Self::F4 => Key::F4,
            Self::F5 => Key::F5,
            Self::F7 => Key::F7,
            Self::F9 => Key::F9,
            Self::Q => Key::Q,
            Self::N => Key::N,
            Self::J => Key::J,
            Self::V => Key::V,
            Self::X => Key::X,
        }
    }
}

/// What is left for the window to do once the library has acted on a press: `QUORRA_ACT_*`.
///
/// **Answered, so it is named and counted**, as a control kind is. Three values are not
/// `viewer_host::WindowAct`s: [`Self::Said`], [`Self::Nothing`], for a press that needed nothing of the window —
/// a key with no meaning, or one whose command the library has already sent — and [`Self::Say`],
/// for a press the window owes the person a sentence about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum ActKind {
    /// Nothing for the window to do: the events are the whole answer.
    Nothing = 0,
    /// Say `quorra_key_said`'s sentence where this window says things.
    Say = 1,
    /// Move the view by `by` logical pixels, downwards for a positive number.
    ScrollBy = 2,
    /// Copy what is selected: `quorra_copy`, then the platform's clipboard.
    Copy = 3,
    /// Show the find bar, or put the keyboard back in it.
    Find = 4,
    /// Show or hide the panel of trees.
    Panel = 5,
    /// Show the levels this reader has set for what a document asserts over them.
    Restrictions = 6,
    /// Show the third-party notices this binary carries.
    Notices = 7,
    /// Start §12.4.4's presentation, or stop the one that is running.
    Present = 8,
    /// Open this window's print dialogue.
    Print = 9,
    /// Convert to ISO 19005 at the target and profile the window holds.
    Archive = 10,
    /// Put the archive chooser up again.
    ChooseArchive = 11,
    /// Leave full screen.
    LeaveFullScreen = 12,
    /// Move on to the next of Table 29's six arrangements.
    NextLayout = 13,
    /// Magnify until every §12.7 control fits the `/Rect` its document states.
    FitControls = 14,
    /// Arm §12.5.6.6's free-text drag.
    FreeText = 15,
    /// Start or stop §12.9's measuring.
    Measure = 16,
    /// Stop the draw the window has warned about.
    AbortDrawing = 17,
    /// Show the next of the documents this window has open.
    NextDocument = 18,
    /// Close the document in front, or the window where it is the only one.
    CloseDocument = 19,
    /// Ask the person for a document and open it beside the one showing.
    OpenDocument = 20,
    /// Turn §10.8.3's separation simulation on, or off again.
    Separations = 21,
    /// Show §14.11.2.2's guidelines for the page boundaries, or stop showing them.
    Guidelines = 22,
    /// Fetch the European Union's trusted lists into the directory the reader named.
    TrustedLists = 23,
    /// Open the next signature's signed revision in a tab of its own (ADR 3992).
    SignedRevision = 24,
    /// Put the preferences dialogue up: in a window, a `QUORRA_OWED_PREFERENCES` (ADR 4191).
    Preferences = 25,
    /// Fetch the focused document's signers' revocation status (ADR 4216).
    FetchRevocation = 26,
    /// Save what was fetched into the document's security store (ADR 4216): a session caller's
    /// `quorra_save_revocation` (ADR 9202).
    SaveRevocation = 27,
    /// Stop the conversion to ISO 19005 running in the window: its worker is ended and nothing is
    /// written (ADR 4442).
    StopArchive = 28,
    /// Start or stop taking hold of annotations on the page: the caller's own gesture, with
    /// `quorra_annotation_at` and `quorra_annotation_quad` for what is under the pointer and
    /// where the held one is (ADR 8389).
    Arrange = 29,
    /// Delete the annotation the caller holds; with none held the caller says so (ADR 8389).
    DeleteHeld = 30,
    /// Ask the person for a file and attach it to the document: the caller's chooser, then
    /// `quorra_attach` (ADR 8887).
    AttachToDocument = 31,
    /// Ask the person for a file to attach to a page, placed by the next press (ADR 8887).
    AttachToPage = 32,
    /// Ask the person which attached file to remove, from `quorra_attachments_read`'s names, then
    /// `quorra_detach` (ADR 8887).
    Detach = 33,
    /// Look for the next place the words last searched for stand.
    FindNext = 34,
    /// Look for the place before.
    FindPrevious = 35,
    /// Show the panel of trees turned to one tab, whose `QUORRA_TAB_*` is in `by`.
    ShowPanel = 36,
    /// Change to one of Table 29's arrangements, in `by` by its place in that table's order. No key means it; a menu entry does.
    Layout = 37,
    /// Put up the list of every command, in which a person types what they want.
    FindCommand = 38,
    /// Ask the person where a copy of the document goes, then `quorra_window_save_copy`. A
    /// `quorra_window *` alone answers it (ADR 11172).
    SaveCopy = 39,
    /// Put up *Notices*, the list of everything the program said: `quorra_notices_read` (ADR 11272).
    Said = 40,
    /// Put the keyboard into the field with the page's number (ADR 11312).
    GoToPage = 41,
    /// Show the panel that holds *What I Changed*, with the keyboard on the newest line (ADR 11322).
    ShowChanges = 42,
    /// *Save a Clean Copy…*: the list of what to leave out put up, `quorra_window_list_read` (ADR 11330).
    CleanCopy = 43,
    /// *Earlier States…*: the list of them put up, `quorra_window_list_read` (ADR 11332).
    EarlierStates = 44,
    /// *Save a Copy with a Password…*: the list with the lines to type it in put up,
    /// `quorra_window_list_read` (ADR 11420).
    LockedCopy = 45,
    /// *Save a Copy without a Password…*: what it means, put up by the same call.
    UnlockedCopy = 46,
    /// *Open Recent…*: the list of the last files put up, by the same call (ADR 11442).
    OpenRecent = 47,
    /// *Take Out What Is Marked…*: what goes and what stays, put up by the same call (ADR 11495).
    TakeOut = 48,
    /// *Save a Copy for Certain People…*: who they are, and what each may do, one step after another put up
    /// by the same call (ADR 11549).
    CopyForPeople = 49,
    /// *Make Smaller…*: its dialogue put up, `quorra_window_smaller_open` (ADR 11588).
    MakeSmaller = 50,
    /// What is next with the file that was written: a list put up by `quorra_window_list_read` (ADR 11659).
    NextErrand = 51,
    /// *Page Range…*: the line the pages are typed in, put up by the same call (ADR 11705). The list of
    /// pages is shown beside the document, as for [`Self::ShowPanel`].
    PageRange = 52,
    /// *All Pages*: the list of pages in the document's place, where the number is 1, or back in its panel,
    /// where it is 0 (ADR 11748). Nothing is done yet: the caller answers with `quorra_window_grid_give`.
    AllPages = 53,
}

impl ActKind {
    /// How many acts this build answers with: `QUORRA_ACT_COUNT`. Not part of `quorra_abi_check`,
    /// for [`KeyKind::COUNT`]'s reason; `quorra_act_name` names one a caller has no arm for.
    pub const COUNT: u32 = 54;

    /// The act a window act is, and the number it carries: [`WindowAct::ScrollBy`]'s distance, the
    /// place of [`WindowAct::ShowPanel`]'s tab or [`WindowAct::Layout`]'s arrangement, and zero for
    /// every other. Exhaustive with no catch-all arm.
    #[must_use]
    pub const fn of(act: WindowAct) -> (Self, f32) {
        let kind = match act {
            WindowAct::ScrollBy(by) => return (Self::ScrollBy, by),
            WindowAct::ShowPanel(tab) => {
                return (Self::ShowPanel, place(crate::tabs::number(tab)));
            }
            WindowAct::ShowChanges => {
                return (Self::ShowChanges, place(crate::tabs::DOCUMENT));
            }
            WindowAct::Layout(layout) => {
                return (
                    Self::Layout,
                    place(viewer_host::arrangement::layout_index(layout)),
                );
            }
            WindowAct::FindAgain { backward: false } => Self::FindNext,
            WindowAct::FindAgain { backward: true } => Self::FindPrevious,
            WindowAct::Copy => Self::Copy,
            WindowAct::Find => Self::Find,
            WindowAct::Panel => Self::Panel,
            WindowAct::Restrictions => Self::Restrictions,
            WindowAct::Notices => Self::Notices,
            WindowAct::Present => Self::Present,
            WindowAct::Print => Self::Print,
            WindowAct::Archive => Self::Archive,
            WindowAct::ChooseArchive => Self::ChooseArchive,
            WindowAct::LeaveFullScreen => Self::LeaveFullScreen,
            WindowAct::NextLayout => Self::NextLayout,
            WindowAct::FitControls => Self::FitControls,
            WindowAct::FreeText => Self::FreeText,
            WindowAct::Measure => Self::Measure,
            WindowAct::AbortDrawing => Self::AbortDrawing,
            WindowAct::NextDocument => Self::NextDocument,
            WindowAct::CloseDocument => Self::CloseDocument,
            WindowAct::OpenDocument => Self::OpenDocument,
            WindowAct::FindCommand => Self::FindCommand,
            WindowAct::GoToPage => Self::GoToPage,
            WindowAct::Separations => Self::Separations,
            WindowAct::Guidelines => Self::Guidelines,
            WindowAct::TrustedLists => Self::TrustedLists,
            WindowAct::SignedRevision => Self::SignedRevision,
            WindowAct::Preferences => Self::Preferences,
            WindowAct::FetchRevocation => Self::FetchRevocation,
            WindowAct::SaveRevocation => Self::SaveRevocation,
            WindowAct::SaveCopy => Self::SaveCopy,
            WindowAct::LockedCopy => Self::LockedCopy,
            WindowAct::UnlockedCopy => Self::UnlockedCopy,
            WindowAct::CopyForPeople => Self::CopyForPeople,
            WindowAct::MakeSmaller => Self::MakeSmaller,
            WindowAct::CleanCopy => Self::CleanCopy,
            WindowAct::EarlierStates => Self::EarlierStates,
            WindowAct::ChoosePages(viewer_host::page_choice::WhichOnes::Range) => Self::PageRange,
            WindowAct::AllPages => return (Self::AllPages, 1.0),
            // The pages are chosen already, and the list that shows it comes beside the document.
            WindowAct::ChoosePages(_) => {
                return (
                    Self::ShowPanel,
                    place(crate::tabs::number(viewer_host::Tab::Pages)),
                );
            }
            WindowAct::Remembered(viewer_host::remembered::Wants::List) => Self::OpenRecent,
            WindowAct::BlackOut(viewer_host::blackout::Act::TakeOut) => Self::TakeOut,
            WindowAct::StopArchive => Self::StopArchive,
            WindowAct::Arrange => Self::Arrange,
            WindowAct::DeleteHeld => Self::DeleteHeld,
            // The window carries these out itself and owes the box (ADR 11421); so does it with
            // the strip beside the page and its cards (ADR 11471).
            WindowAct::Note
            | WindowAct::Remembered(_)
            | WindowAct::InTheBox(_)
            | WindowAct::Decide(_)
            | WindowAct::SignatureLayer
            | WindowAct::IsThisSigned
            | WindowAct::AsSigned(_)
            | WindowAct::ChangedPlace { .. }
            | WindowAct::BlackOut(_) => Self::Nothing,
            WindowAct::Files(viewer_host::attaching::Files::AttachToDocument) => {
                Self::AttachToDocument
            }
            WindowAct::Files(viewer_host::attaching::Files::AttachToPage) => Self::AttachToPage,
            WindowAct::Files(viewer_host::attaching::Files::Detach) => Self::Detach,
        };
        (kind, 0.0)
    }

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Nothing,
            1 => Self::Say,
            2 => Self::ScrollBy,
            3 => Self::Copy,
            4 => Self::Find,
            5 => Self::Panel,
            6 => Self::Restrictions,
            7 => Self::Notices,
            8 => Self::Present,
            9 => Self::Print,
            10 => Self::Archive,
            11 => Self::ChooseArchive,
            12 => Self::LeaveFullScreen,
            13 => Self::NextLayout,
            14 => Self::FitControls,
            15 => Self::FreeText,
            16 => Self::Measure,
            17 => Self::AbortDrawing,
            18 => Self::NextDocument,
            19 => Self::CloseDocument,
            20 => Self::OpenDocument,
            21 => Self::Separations,
            22 => Self::Guidelines,
            23 => Self::TrustedLists,
            24 => Self::SignedRevision,
            25 => Self::Preferences,
            26 => Self::FetchRevocation,
            27 => Self::SaveRevocation,
            28 => Self::StopArchive,
            29 => Self::Arrange,
            30 => Self::DeleteHeld,
            31 => Self::AttachToDocument,
            32 => Self::AttachToPage,
            33 => Self::Detach,
            34 => Self::FindNext,
            35 => Self::FindPrevious,
            36 => Self::ShowPanel,
            37 => Self::Layout,
            38 => Self::FindCommand,
            39 => Self::SaveCopy,
            40 => Self::Said,
            41 => Self::GoToPage,
            42 => Self::ShowChanges,
            43 => Self::CleanCopy,
            44 => Self::EarlierStates,
            45 => Self::LockedCopy,
            46 => Self::UnlockedCopy,
            47 => Self::OpenRecent,
            48 => Self::TakeOut,
            49 => Self::CopyForPeople,
            50 => Self::MakeSmaller,
            51 => Self::NextErrand,
            52 => Self::PageRange,
            53 => Self::AllPages,
            _ => return None,
        })
    }

    /// The name, NUL-terminated for `const char *`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Nothing => "Nothing\0",
            Self::Say => "Say\0",
            Self::ScrollBy => "ScrollBy\0",
            Self::Copy => "Copy\0",
            Self::Find => "Find\0",
            Self::Panel => "Panel\0",
            Self::Restrictions => "Restrictions\0",
            Self::Notices => "Notices\0",
            Self::Present => "Present\0",
            Self::Print => "Print\0",
            Self::Archive => "Archive\0",
            Self::ChooseArchive => "ChooseArchive\0",
            Self::LeaveFullScreen => "LeaveFullScreen\0",
            Self::NextLayout => "NextLayout\0",
            Self::FitControls => "FitControls\0",
            Self::FreeText => "FreeText\0",
            Self::Measure => "Measure\0",
            Self::AbortDrawing => "AbortDrawing\0",
            Self::NextDocument => "NextDocument\0",
            Self::CloseDocument => "CloseDocument\0",
            Self::OpenDocument => "OpenDocument\0",
            Self::Separations => "Separations\0",
            Self::Guidelines => "Guidelines\0",
            Self::TrustedLists => "TrustedLists\0",
            Self::SignedRevision => "SignedRevision\0",
            Self::Preferences => "Preferences\0",
            Self::FetchRevocation => "FetchRevocation\0",
            Self::SaveRevocation => "SaveRevocation\0",
            Self::StopArchive => "StopArchive\0",
            Self::Arrange => "Arrange\0",
            Self::DeleteHeld => "DeleteHeld\0",
            Self::AttachToDocument => "AttachToDocument\0",
            Self::AttachToPage => "AttachToPage\0",
            Self::Detach => "Detach\0",
            Self::FindNext => "FindNext\0",
            Self::FindPrevious => "FindPrevious\0",
            Self::ShowPanel => "ShowPanel\0",
            Self::Layout => "Layout\0",
            Self::FindCommand => "FindCommand\0",
            Self::SaveCopy => "SaveCopy\0",
            Self::Said => "Said\0",
            Self::GoToPage => "GoToPage\0",
            Self::ShowChanges => "ShowChanges\0",
            Self::CleanCopy => "CleanCopy\0",
            Self::EarlierStates => "EarlierStates\0",
            Self::LockedCopy => "LockedCopy\0",
            Self::UnlockedCopy => "UnlockedCopy\0",
            Self::OpenRecent => "OpenRecent\0",
            Self::TakeOut => "TakeOut\0",
            Self::CopyForPeople => "CopyForPeople\0",
            Self::MakeSmaller => "MakeSmaller\0",
            Self::NextErrand => "NextErrand\0",
            Self::PageRange => "PageRange\0",
            Self::AllPages => "AllPages\0",
        }
    }

    /// The number, as C sees it.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// A place in a list of six, as the number an act carries.
#[expect(
    clippy::cast_precision_loss,
    reason = "a tab or an arrangement, of which there are six each"
)]
const fn place(index: usize) -> f32 {
    index as f32
}

#[cfg(test)]
mod tests {
    use super::{ActKind, KeyKind};
    use viewer_host::{Key, WindowAct};

    /// Every key `viewer-host` binds has exactly one number here, and the number goes back to it.
    #[test]
    fn every_key_the_table_binds_has_one_number_and_it_goes_back() {
        assert_eq!(Key::ALL.len(), KeyKind::COUNT as usize);
        let mut seen = std::collections::BTreeSet::new();
        for key in Key::ALL {
            let kind = KeyKind::of(*key);
            assert!(seen.insert(kind), "{key:?} shares a number");
            assert_eq!(KeyKind::from_code(kind as u32), Some(kind));
            assert_eq!(kind.key(), *key);
        }
        assert_eq!(KeyKind::from_code(KeyKind::COUNT), None);
    }

    /// Every act has a number, a name and a way back, and the first number past the count is none.
    #[test]
    fn every_act_has_a_number_and_a_name() {
        for code in 0..ActKind::COUNT {
            let kind = ActKind::from_code(code).expect("every number below the count is an act");
            assert_eq!(kind.code(), code);
            assert!(kind.name().ends_with('\0'));
        }
        assert_eq!(ActKind::from_code(ActKind::COUNT), None);
        assert_eq!(
            ActKind::of(WindowAct::ScrollBy(-60.0)),
            (ActKind::ScrollBy, -60.0)
        );
        assert_eq!(ActKind::of(WindowAct::Find), (ActKind::Find, 0.0));
        assert_eq!(
            ActKind::of(WindowAct::ShowPanel(viewer_host::Tab::Document)),
            (ActKind::ShowPanel, 5.0)
        );
    }
}
