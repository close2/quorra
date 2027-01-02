//! What a key press means, stated once for every host that has a keyboard.
//!
//! # Why the decision is here and not in a host
//!
//! Three windowed hosts with three key tables disagree (ADR 0526): `f` opening the find bar in one
//! and arming §12.5.6.6's free-text drag in another; the Up and Down keys scrolling the view in one
//! host and turning the page in two; Escape clearing the selection in two and **quitting the
//! program** in the third. The four-consumer rule `doc/todo/30` is written under — a feature lands
//! on the boundary and every host adopts it — is a rule about *features*, and it had no purchase at
//! all on the thing a person actually touches.
//!
//! The argument for putting the table here is [`crate::presentation`]'s and [`crate::clock`]'s
//! verbatim (ADRs 0470, 0473): **which sentence a window is obeying is shared, and
//! `gdk::Key` against `Qt::Key` against `winit::keyboard::Key` is what a toolkit is.** A host
//! translates its toolkit's key into [`Key`] and asks [`meaning`]; what it supplies is the
//! translation and the platform call, and nothing else.
//!
//! It is deliberately **not** in [`viewer_core`], for that crate's rule 5: a key press is chrome,
//! and a crate whose whole subject is a document has no opinion about which key a window binds.
//! Half of this table is not a message at all — see [`WindowAct`].
//!
//! # What the standard says about a key, which is two sentences
//!
//! Almost every row below is a **documented choice** rather than a reading, and saying which is
//! which is the point of this section. The standard names a key exactly twice.
//!
//! §12.5.1, on moving between a page's annotations:
//!
//! > Interactive PDF processors may permit the user to navigate through the annotations on a page
//! > by using the keyboard (in particular, the tab key).
//!
//! — a permission, and the only key in the standard with a job attached. The *order* it moves in is
//! the document's (Table 31's `/Tabs`), which is [`viewer_core::Command::Focused`]'s business.
//!
//! §12.4.4.2, on a navigation request in a presentation, gives one as an EXAMPLE —
//!
//! > Pressing an arrow key.
//!
//! — and then again in the requirement itself: "\[i]f the user requests to navigate forward (such as
//! an arrow key press) and there is a current navigation node". Both sentences are inside the
//! presentation subclause, which is why [`Mode`] exists below rather than being folded away.
//!
//! Everything else — a letter for a copy, a letter for a save, which key leaves full screen — is
//! stated nowhere, and this module is where those choices are written down as choices.
//!
//! # The choices, and the three disagreements they settle
//!
//! - **Up and Down move the *view*, and Left, Right, Page Up, Page Down and Space move between
//!   *pages*.** Both readings were live in this tree and neither is derivable: §12.4.4.2's "arrow
//!   key press" is an example of a navigation request and says nothing about which arrow. What
//!   decides it is that a reader has both jobs and only six keys, and that since ADR 0442 every
//!   host scrolls with the wheel — so binding all four arrows to a page turn spent two keys on a
//!   job three other keys already do and left the view with none.
//! - **In a presentation the arrows navigate, all four of them.** That *is* §12.4.4.2's sentence,
//!   and it costs nothing: a presented page fills the screen, so there is no view to move.
//! - **Escape clears the selection, and leaves full screen first.** `viewer-ui` quit the process
//!   here, which is the outlier and is worse than surprising: this program has had
//!   [`viewer_core::Command::Save`] and a `Query::Dirty` since long before it had a full screen, so
//!   a key that exits without asking is a key that can throw away an edit a reader made. Leaving
//!   full screen takes precedence for [`crate::presentation`]'s stated reason — no clause says how
//!   full screen ends, and a reader who cannot get their chrome back has had a restriction imposed
//!   on them by somebody else's file.
//! - **Escape also stops a draw the window has warned about, and only then.** This is the owner's
//!   *"warn the user and allow the user to abort, however don't block"* reaching the three
//!   established windows, and the binding is argued in three parts:
//!
//!   - **Why Escape and not a key of its own.** A key a person has to have learned is no use in
//!     the one situation this exists for, which is somebody sitting in front of a window that is
//!     not answering. Escape is the key every program uses to mean *not that*, this table's own
//!     documentation already says so two rows up, and the fourth window on the confined boundary
//!     has meant exactly this by it since ADR 0713 — so the four agree rather than the three.
//!   - **Why only while the warning is up.** A binding that means two things is a binding a
//!     person has to guess at, unless the window has said which one it means. It has:
//!     [`Waiting::Warned`] is the state a window enters by *saying*
//!     [`crate::status::still_drawing`], which names this key, and leaves when the draw ends — so
//!     the meaning changes when the sentence offering it does rather than when a clock passes.
//!     With no warning up, Escape clears the selection as it always did.
//!   - **Why a presentation still leaves full screen instead.** Table 29's `FullScreen` shows
//!     "no menu bar, window controls, or any other window visible", so the warning is not on the
//!     screen at all while one is running — and a key that did the thing an unseen sentence
//!     offered would be the guess this row exists to avoid. Escape leaves full screen, the
//!     sentence appears, and the next Escape stops the draw. The window stays responsive
//!     throughout either way, because the drawing is not on the toolkit's thread
//!     ([`crate::drawing`]).
//! - **`f` opens the find bar**, which two of the three hosts already meant by it, and §12.5.6.6's
//!   free-text drag moves to `t`, which nothing bound.
//! - **Shift with the left or the right arrow steps back or forward along the window's history of
//!   views** ([`viewer_core::Command::History`]), the arrows a page is turned on with the one
//!   modifier this table reads; the standard names no key for it and keeps no history (ADR 2805).
//! - **Shift with `t` fetches the European Union's trusted lists** ([`WindowAct::TrustedLists`]),
//!   on the letter they are named after; `t` alone stays §12.5.6.6's free text (ADR 2886).
//! - **Shift with `r` fetches the signers' revocation status** ([`WindowAct::FetchRevocation`])
//!   from the locations their certificates name, and **Control and Shift with `r` saves what was
//!   fetched into the document** ([`WindowAct::SaveRevocation`]); `r` alone stays the restrictions
//!   menu, and the standard names no key for either (ADR 4216).
//! - **Shift with `o` opens a signature's signed revision** ([`WindowAct::SignedRevision`]): `o`
//!   opens the panel of what the document holds, and the shifted letter opens what it held when
//!   it was signed; the standard names no key for it (ADR 3992).
//! - **Control with Delete removes an attached file** ([`WindowAct::Files`]); attaching one stands in
//!   the menus alone, because it writes into the document and a chord hit by mistake should not
//!   (ADR 10756).
//! - **Control with `d`, and Alt with Enter, show what is known about the document**
//!   ([`WindowAct::ShowPanel`]): the key most programs open a file's details on (ADR 10756).
//! - **The chords every program of a system shares work beside our letters** (ADR 10756): Control
//!   with `z`, `y`, `a`, the signs and the digits, Alt with the arrows, and the function keys. Four
//!   of them differ from system to system, which is what [`System`] is for (ADR 11148).
//! - **While a presentation is running, the three keys that ask for chrome mean nothing.** §7.7.2's
//!   Table 29 states `FullScreen` as
//!
//!   > Full-screen mode, with no menu bar, window controls, or any other window visible
//!
//!   so a find bar, a panel of trees and a card of notices are exactly what may not appear. This is
//!   the one place in the table where a *clause* takes a binding away, and [`Chrome::HIDDEN`] is
//!   the same sentence applied to the widgets.
//!
//!   [`Chrome::HIDDEN`]: crate::presentation::Chrome::HIDDEN
//!
//! # What a host still owns
//!
//! **Chrome takes a key before the page does, and that ordering is each host's own.** A §12.7.4.3
//! field with the keyboard, an open find bar, a modal card over the page: a key that reaches one of
//! those never reaches this table, and which widget has the focus is not something a shared value
//! can know. What this module states is what a press means **once it has reached the page**.
//!
//! **Modifiers are [`Modifiers`], and there are three of them.** `shift` is §12.5.1's tab key, which needs
//! a direction that winit reports one key for. `ctrl` is the conventional binding for an operation
//! a person already knows the key for, and it is here because of what its absence did: the table
//! never saw a Control at all, so every host discarded it before asking, and Ctrl + P entered
//! §12.4.4's presentation while Ctrl + C copied by coincidence. Both are wrong in the same way —
//! a key that means the unmodified thing is a key that ignores what the person held down.
//!
//! **Control selects a table of its own** ([`ctrl_meaning`]), and a key with no row in it means
//! *nothing*. That is the half worth stating: a modifier this program does not bind is a modifier
//! whose press belongs to something else — a window manager, a toolkit accelerator, a shortcut a
//! desktop added — and answering it with the unmodified binding is a window acting on a keystroke
//! that was not addressed to it. ADR 1192.
//!
//! **Alt has a table of its own too** (`alt_meaning`), of three rows, and binds nothing else: a
//! letter with Alt opens a menu, which is the toolkit's.
//!
//! What the chrome takes first is unchanged and is still each host's: by the time a press reaches
//! the page, the widget that wanted Ctrl + C has already had it.

use pdf_model::view::{FieldName, Markup};
use pdf_model::viewer_preferences::PageLayout;
use pdf_syntax::ObjectId;

use crate::answering::{Answering, NotYet};
use crate::attaching::Files;
use viewer_core::{Command, Edit, FocusMove, PageTarget, Retrace, RotateView, Selection, Zoom};

/// What a person does with [`WindowAct::AsSigned`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The key went down, or repeats itself while it is held.
    Begun,
    /// The key was let go, or the window lost the keyboard: a window says so whether it was held or not.
    LetGo,
    /// The command was chosen, which stays until it is chosen again.
    Turned,
}

/// A key this program has a meaning for.
///
/// A closed set rather than a character and a name, and that is what makes the table checkable: a
/// host maps its toolkit's key onto one of these or onto nothing, [`Key::ALL`] is every one of
/// them, and a host's test walks that list to prove its own translation states a key for each.
/// Adding a row below therefore fails to compile in three hosts, which is the mechanism
/// `doc/ui-boundary.md` prefers to a catch-all arm.
///
/// **A letter is the letter, not the keystroke.** Case is the host's to fold: `A` is what a person
/// pressing the `a` key produces with or without Shift, because none of the letters below means a
/// second thing when shifted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// The letter `a` — select everything on the page.
    A,
    /// The letter `b` — §14.11.2.2's guidelines for the page boundaries.
    B,
    /// The letter `c` — §14.8.2.5's copy.
    C,
    /// The letter `d` — the next place changed after a signature; with Control, what is known about
    /// the document ([`WindowAct::ShowPanel`], ADR 10756).
    D,
    /// The letter `e` — take hold of an annotation on the page, to delete, move or resize it
    /// ([`crate::annotating`], ADR 8389).
    E,
    /// The letter `f` — the find bar.
    F,
    /// The letter `g` — with Control, the next place the search finds.
    G,
    /// The letter `h` — §12.5.6.10's highlight.
    H,
    /// The letter `j` — §12.5.6.10's wavy underline.
    J,
    /// The letter `k` — §12.5.6.10's strike-out.
    K,
    /// The letter `l` — Table 29's next arrangement.
    L,
    /// The letter `m` — §12.9's measuring.
    M,
    /// `n`.
    N,
    /// The letter `o` — the panel of trees.
    O,
    /// The letter `p` — §12.4.4's presentation.
    P,
    /// The letter `q` — with Alt, the search for a command.
    Q,
    /// The letter `r` — the menu of `CLAUDE.md`'s four restriction levels
    /// ([`crate::restriction`]).
    R,
    /// The letter `s` — §7.5.6's incremental save.
    S,
    /// The letter `t` — §12.5.6.6's free text.
    T,
    /// The letter `u` — §12.5.6.10's underline.
    U,
    /// The letter `v` — the document as it was signed, for as long as the key is held
    /// ([`WindowAct::AsSigned`], ADR 11509).
    V,
    /// The letter `x` — with Control the pages chosen in the list of pages are cut
    /// ([`crate::page_choice`]); over the page it means nothing.
    X,
    /// The letter `w` — the magnification every §12.7 control fits at.
    W,
    /// The letter `y` — redo.
    Y,
    /// The letter `z` — undo.
    Z,
    /// The digit `0` — fit the page; with Control, what the system uses it for ([`System`]).
    Zero,
    /// The digit `1` — with Control, the page at its actual size on Windows.
    One,
    /// The digit `2` — with Control, the page's width fitted.
    Two,
    /// The digit `9` — with Control, the whole page fitted on GNOME and KDE.
    Nine,
    /// `+`, on whichever of a layout's keys produces it.
    Plus,
    /// `-`.
    Minus,
    /// `=`, which is `+` without the Shift on most layouts and is bound as its equal.
    Equals,
    /// `,` — with Control, the preferences.
    Comma,
    /// `/` — the find bar's other key, which every host has bound since it had a find bar.
    Slash,
    /// `?` — the third-party notices this binary is obliged to carry.
    Question,
    /// Escape.
    Escape,
    /// Delete — the held annotation deleted ([`crate::annotating`], ADR 8389).
    Delete,
    /// Tab — §12.5.1's own key.
    Tab,
    /// The space bar.
    Space,
    /// Enter, or Return — the key that presses a push-button §12.5.1's focus is on, and nothing
    /// else on the page ([`crate::pressed`], ADR 1357).
    Enter,
    /// Home.
    Home,
    /// End.
    End,
    /// The Left arrow.
    Left,
    /// The Right arrow.
    Right,
    /// The Up arrow.
    Up,
    /// The Down arrow.
    Down,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// The function key F3 — the next place the search finds, and with Shift the one before.
    F3,
    /// The function key F4 — the side panel on Windows and in the plain window.
    F4,
    /// The function key F5 — §12.4.4's presentation.
    F5,
    /// The function key F7 — the side panel on KDE.
    F7,
    /// The function key F9 — the side panel on GNOME.
    F9,
}

impl Key {
    /// Whether the key writes a character where a field has the keyboard: a letter, a digit or a sign.
    #[must_use]
    pub const fn writes(self) -> bool {
        !matches!(
            self,
            Self::Escape
                | Self::Delete
                | Self::Tab
                | Self::Enter
                | Self::Space
                | Self::Home
                | Self::End
                | Self::Left
                | Self::Right
                | Self::Up
                | Self::Down
                | Self::PageUp
                | Self::PageDown
                | Self::F3
                | Self::F4
                | Self::F5
                | Self::F7
                | Self::F9
        )
    }

    /// Every key this program binds, so that a host can be held to translating all of them.
    ///
    /// The list is checked against the enumeration by
    /// `every_key_is_in_the_list_a_host_is_held_to`, which is the one thing a hand-written
    /// array of variants can get wrong.
    pub const ALL: &'static [Self] = &[
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::H,
        Self::J,
        Self::K,
        Self::L,
        Self::M,
        Self::N,
        Self::O,
        Self::P,
        Self::Q,
        Self::R,
        Self::S,
        Self::T,
        Self::U,
        Self::V,
        Self::X,
        Self::W,
        Self::Y,
        Self::Z,
        Self::Zero,
        Self::One,
        Self::Two,
        Self::Nine,
        Self::Plus,
        Self::Minus,
        Self::Equals,
        Self::Comma,
        Self::Slash,
        Self::Question,
        Self::Escape,
        Self::Delete,
        Self::Tab,
        Self::Space,
        Self::Enter,
        Self::Home,
        Self::End,
        Self::Left,
        Self::Right,
        Self::Up,
        Self::Down,
        Self::PageUp,
        Self::PageDown,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::F7,
        Self::F9,
    ];
}

/// Which modifier keys were down when the press arrived.
///
/// **A value rather than two `bool` parameters**, for the reason [`Mode`] and [`Waiting`] give
/// one row below: `meaning(key, true, false, …)` at a call site has said nothing about which of
/// them is which, and the two do entirely different things — `shift` chooses between two rows of
/// the same table, `ctrl` chooses a different table.
///
/// A modifier this program does not name is not here at all: Meta and the platform key belong to a
/// window manager, and a host that folded one of them into `ctrl` would bind a key it was not
/// given. Alt is here for four rows ([`WindowAct::ShowPanel`], [`WindowAct::FindCommand`] and the history of views); with any
/// other key it means nothing, since a letter with Alt opens a toolkit's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Shift, which §12.5.1's tab key needs a direction from.
    pub shift: bool,
    /// Control, which selects [`ctrl_meaning`]'s table instead of the unmodified one.
    pub ctrl: bool,
    /// Alt, which steps along the history of views with an arrow and shows the document's details
    /// with Enter (ADR 10756), and puts up the search for a command with Q (ADR 10751).
    pub alt: bool,
}

impl Modifiers {
    /// Nothing held down, which is what most presses are.
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
    };
    /// Shift alone.
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    /// Control alone.
    pub const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };
    /// Control and Shift together.
    pub const CTRL_SHIFT: Self = Self {
        shift: true,
        ..Self::CTRL
    };
    /// Alt alone.
    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
}

/// Whose customs a window follows, which decides the few keys the systems do not agree about.
///
/// Four commands have another key from one system to the next: the actual size, the whole page, the
/// side panel, and which of two keys a menu shows for redoing and for the document's details. A
/// person's fingers know their system's, whatever program is open (ADR 10756), so a window names
/// its system and [`meaning`] answers for it. Everything else is the same on all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum System {
    /// Windows.
    Windows,
    /// GNOME, whose window is the GTK one.
    Gnome,
    /// KDE, whose window is the Qt one.
    Kde,
    /// The windows that draw their own controls, on whatever system: they take Windows' keys, the
    /// ones most people have met (`doc/products/menu-map-winit.md`).
    Plain,
}

impl System {
    /// Every system, so that a check can ask about each.
    pub const ALL: [Self; 4] = [Self::Windows, Self::Gnome, Self::Kde, Self::Plain];

    /// The function key this system's programs show and hide a side panel with.
    #[must_use]
    pub const fn side_panel_key(self) -> Key {
        match self {
            Self::Windows | Self::Plain => Key::F4,
            Self::Gnome => Key::F9,
            Self::Kde => Key::F7,
        }
    }

    /// The digit that means the page's actual size with Control, and the one that means the whole
    /// page. GNOME and KDE call Control and `0` the *normal size*; Windows' programs fit the page.
    #[must_use]
    pub const fn size_keys(self) -> (Key, Key) {
        match self {
            Self::Windows | Self::Plain => (Key::One, Key::Zero),
            Self::Gnome | Self::Kde => (Key::Zero, Key::Nine),
        }
    }
}

/// Whether §12.4.4's presentation is running, which two rows of the table depend on.
///
/// Not a `bool`, because a host reading `meaning(key, shift, true)` at a call site has been told
/// nothing about which `true` that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// A window with its chrome, which is what a document is read in.
    #[default]
    Reading,
    /// §12.4.4's presentation, full screen and with Table 29's "no … other window visible".
    Presenting,
}

impl Mode {
    /// The mode a window is in while its presentation is as `presenting` says: presenting while
    /// §12.4.4's presentation holds the screen full, reading otherwise.
    #[must_use]
    pub const fn of(presenting: &crate::Presenting) -> Self {
        if presenting.full_screen() {
            Self::Presenting
        } else {
            Self::Reading
        }
    }
}

/// Something only the window knows how to do, so the table names it and stops.
///
/// The other half of [`Meaning`], and the reason a key table cannot simply be a map onto
/// [`viewer_core::Command`]: a clipboard is a platform's, a panel is chrome, and the magnification
/// every control fits at is a number the page's controls measured. Each of these is a *decision
/// already taken* somewhere in this crate or in a host — what the table adds is that all three
/// hosts take it on the same key.
///
/// Exhaustive by construction and not `#[non_exhaustive]`, for `doc/ui-boundary.md`'s reason: a
/// host that grew a catch-all arm here is a host where the next binding goes to be ignored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowAct {
    /// Move the view by this many **logical** pixels, downwards for a positive number.
    ///
    /// Logical rather than device, which is why it is here rather than a
    /// [`viewer_core::Command::Scroll`] the table could have built for itself: that message speaks
    /// device pixels and this value has no display to ask. A host multiplies by its own scale, and
    /// the two native hosts already do exactly that for a wheel notch.
    ScrollBy(f32),
    /// §14.8.2.5's text, onto whatever this platform calls a clipboard ([`crate::copying`]).
    Copy,
    /// Show the find bar, or put the keyboard back in it.
    Find,
    /// The next place what the find bar holds is found at, or the one before; with nothing to look
    /// for, the find bar is shown so that a person can say what (ADR 10982's *Find Next*).
    FindAgain {
        /// Whether to go back rather than on.
        backward: bool,
    },
    /// Show the panel, turned to this tab: [`crate::Tab::Document`] is what *Details…* shows.
    ///
    /// Shows and never hides, unlike [`Self::Panel`]: it names what a person wants to see.
    ShowPanel(crate::Tab),
    /// Show the panel at *What I Changed* ([`crate::past::rows`]), which stands under
    /// [`crate::Tab::Document`]. No key states it; the *Edit* menu does (ADR 11280).
    ShowChanges,
    /// Black something out: mark it, look for every place of a word, or take the marks back
    /// ([`crate::blackout::in_a_window::act`]). No key states it; the *Edit* menu does (ADR 11410).
    BlackOut(crate::blackout::Act),
    /// The list of the states the file was saved in ([`crate::earlier_states`]), whose answer opens one
    /// to be read. No key states it; the *Document* menu does (ADR 11332).
    EarlierStates,
    /// One of the commands about the files that are remembered ([`crate::remembered`]).
    Remembered(crate::remembered::Wants),
    /// *Choose Pages*: the list of pages is shown, and these are chosen in it
    /// ([`crate::page_choice::in_a_window::choose`]).
    ChoosePages(crate::page_choice::WhichOnes),
    /// *All Pages*: the list of pages in the document's place, or the page there again
    /// ([`crate::page_grid::all_pages`], ADR 11748). No key states it; the *View* menu does.
    AllPages,
    /// Show or hide the panel of trees — §12.3.3's outline, §8.11.4.3's layers, §7.11.4's files.
    Panel,
    /// Show the levels this reader has set for what a document asserts over them
    /// ([`crate::restriction`]).
    ///
    /// **A window act rather than a [`Command`]**, for this half of the table's standing reason:
    /// what a menu *is* differs in every host — a `gtk4::MenuButton`, a `QMenuBar`, a card this
    /// program draws — and what it offers does not. The key exists because one of the three
    /// windows has no chrome to hang a menu off at all, and `CLAUDE.md`'s "it shall always be
    /// possible to turn them off" is not kept by a menu two windows of three can reach (ADR 1145).
    Restrictions,
    /// Show the third-party notices this binary is obliged to carry with it.
    ///
    /// A licence obligation with a surface: the two licences covering the compiled-in standard 14
    /// font programs (§9.6.2.2) both require a *binary* distribution to reproduce their notices,
    /// and a command-line flag is a poor answer for somebody looking at a window.
    Notices,
    /// Start §12.4.4's presentation, or stop the one that is running ([`crate::presentation`]).
    Present,
    /// Ask to print: open this window's print dialogue.
    ///
    /// **A window act rather than a [`Command`], and the split is the sharpest example in this
    /// table of why this half exists.** §7.6.4.2's bit 3 *is* a message —
    /// [`viewer_core::Command::Print`] asks the policy and puts the document into print intent —
    /// but nothing on that boundary can open a dialogue, and `GtkPrintOperation` against a
    /// `QPrinter` against a panel this program draws is what a print system is. So the key names
    /// the job and the window sends the message once it knows what sheet the person chose
    /// (ADR 1180).
    Print,
    /// Convert the document to ISO 19005 (PDF/A) at the target and under the profile the window
    /// holds ([`crate::archiving`]).
    ///
    /// **A window act rather than a [`Command`], for [`Self::Print`]'s reason turned round**:
    /// [`viewer_core::Command::Archive`] asks the policy, but the target and the profile are a
    /// window's to hold — chosen by `--archive`, or in the three steps this key opens where none was — rather
    /// than a command sent with nothing to fill it (ADRs 1954, 11667).
    Archive,
    /// Open the three steps of an archive copy in a window that holds a choice too, so that the next
    /// conversion is to another target or under another profile ([`crate::archiving::steps`], ADR 11667).
    ChooseArchive,
    /// Stop the conversion running in this window: its worker is ended and nothing is written
    /// ([`crate::archiving::Converter::stop`], ADR 4442). With none running it is Escape's own
    /// meaning, the selection cleared, which the window carries out because only it knows.
    StopArchive,
    /// Put up the preferences dialogue: the annotation author and the document memo's budget
    /// ([`crate::preferences`], ADR 4191). A dialogue is a window of its own, so this goes away
    /// while a presentation is running, as [`Self::ChooseArchive`] does.
    Preferences,
    /// Leave full screen, which is what Escape means while one is running.
    LeaveFullScreen,
    /// Move on to the next of Table 29's six arrangements ([`crate::arrangement`]).
    NextLayout,
    /// Change to this one of Table 29's arrangements, which a menu names (ADR 11148).
    ///
    /// A window act for [`Self::NextLayout`]'s reason: which arrangement is on is the window's state.
    Layout(PageLayout),
    /// Magnify until every §12.7 control fits the `/Rect` its document states ([`crate::fit`]).
    FitControls,
    /// Arm §12.5.6.6's free-text drag: the next drag on the page draws the annotation's rectangle.
    FreeText,
    /// A note: beside the marked words, or where the next press is ([`crate::noting::note_by_key`],
    /// ADR 11354).
    Note,
    /// The strip beside the page turned off, or on again ([`crate::signature_strip::named`]), which a menu
    /// names.
    SignatureLayer,
    /// The card that says whether the document is signed ([`crate::signature_strip::named`]), which a menu
    /// names.
    IsThisSigned,
    /// The document in front as it was signed, in its place, or as it is again
    /// ([`crate::signature_strip::named`], ADR 11509).
    AsSigned(Hold),
    /// The next place that was changed after a signature, or the one before
    /// ([`crate::signature_strip::named`], ADR 11508).
    ChangedPlace {
        /// Whether the one before is wanted.
        backward: bool,
    },
    /// This button of the open note's box pressed ([`crate::noting::named`]), which a menu names.
    InTheBox(crate::noting::Button),
    /// §12.5.6.3's state set on the comment whose box is open ([`crate::noting::named`]), which a menu
    /// names.
    Decide(pdf_model::view::CommentState),
    /// Start or stop taking hold of the page's annotations ([`crate::Annotating::toggle_arranging`]):
    /// while it is on, a press holds the annotation under it, a drag moves it and a corner's drag
    /// resizes it. A window act because the mode, the handles and the drag are chrome; what
    /// crosses the boundary is `viewer_core::Edit::Move` or `viewer_core::Edit::Resize` at the
    /// release (ADR 8389).
    Arrange,
    /// Delete the annotation held ([`crate::Annotating::delete_held`]), which only the window
    /// knows; with none held the window says so.
    DeleteHeld,
    /// Start or stop §12.9's measuring: while it is on, presses on the page put down points.
    ///
    /// **A window act rather than a [`Command`]**, and it is the clearest case in this half of
    /// the table: §12.9 states no state at all for a viewer to be in. What it states is the
    /// arithmetic and the formatting, which [`viewer_core::Query::Measure`] answers from the
    /// points a host has collected — so the mode is chrome, the points are the host's, and the
    /// only thing that crosses the boundary is the question. [`crate::measuring`] is the state
    /// and the sentence; a window supplies the presses and somewhere to show the answer.
    Measure,
    /// Stop drawing the page the window has just said is taking a long time
    /// ([`crate::drawing::Drawing::abandon`]).
    ///
    /// **The abort half of the owner's "warn the user and allow the user to abort, however don't
    /// block"**, and it is a [`WindowAct`] rather than a [`Command`] for the reason the whole of
    /// this half of the table exists: a draw is a *host's* thread, `viewer_core` neither knows
    /// that one is running nor is owed an answer for one that is abandoned (trap 20), and the
    /// three windows take the thread back in three different places — `viewer_host::Drawing` in
    /// the two native ones and the composing thread in `viewer-ui`'s.
    AbortDrawing,
    /// Show the next of the documents this window has open, wrapping round to the first.
    ///
    /// **A window act rather than a [`Command`] although it ends in one**, for
    /// [`Self::Separations`]'s reason: *which* documents a window holds and in what order is the
    /// host's — `viewer_core` keeps a map with no order in it and no tab strip to show one — and
    /// what crosses the boundary is [`viewer_core::Command::Focus`] with the name the host
    /// decided on. [`crate::documents`] is the strip and the order. ADR 1264.
    NextDocument,
    /// Close the document in front, or the window where it is the only one.
    ///
    /// The second half is why this is a [`WindowAct`] and not simply
    /// [`viewer_core::Command::Close`]: a window with one document left has nothing to show after
    /// the close, and what "close the window" *is* differs in all three —
    /// `gtk4::Window::close` against `QWidget::close` against an event loop that stops.
    /// [`crate::documents::Close::Last`] is where the two cases divide. ADR 1264.
    CloseDocument,
    /// Ask the person for a document, and open the one they choose beside the one showing.
    ///
    /// **A window act rather than [`viewer_core::Command::Open`] although it ends in one**, for
    /// [`Self::CloseDocument`]'s reason: what a chooser *is* differs in all three windows — a
    /// `gtk4::FileDialog`, a `QFileDialog`, and a line `quorra` draws for a typed path — and the
    /// name the document is opened under is the strip's to hand out ([`crate::Documents::reserve`]).
    /// What every window shares is [`crate::policy::open_chosen`], which is where a path a person
    /// named becomes bytes. ADR 1275.
    OpenDocument,
    /// Turn §10.8.3's separation simulation on, or off again.
    ///
    /// **A window act rather than a [`Command`] although it ends in one**, for this half of the
    /// table's standing reason: the *state* — which of the two pictures this reader has asked
    /// for — is the host's, because `viewer_core` holds no preference a person can toggle and a
    /// window is what shows them which one is on. What crosses the boundary is
    /// [`viewer_core::Command::Separations`] with the answer. ADR 1228.
    Separations,
    /// Show §14.11.2.2's guidelines for the page boundaries, or stop showing them.
    ///
    /// A window act for [`Self::Separations`]' reason: which of the two pictures the reader has
    /// asked for is the window's state, and what crosses is
    /// [`viewer_core::Command::Guidelines`] with the answer. ADR 2440.
    Guidelines,
    /// Fetch the European Union's trusted lists into the directory [`crate::policy::TRUSTED_LISTS`]
    /// named, at the reader's network level, and word every verdict from what is kept
    /// ([`crate::trusted_list_fetch`], ETSI TS 119 615 clauses 4.1 and 4.2).
    ///
    /// **A window act rather than a [`Command`] although it ends in one**, for
    /// [`Self::OpenDocument`]'s reason: the transmission is a host's and never the core's or the
    /// confined worker's (`CLAUDE.md` principle 3), the question at `ask` is a window's dialogue,
    /// and what crosses the boundary is [`viewer_core::Command::Trust`] read again from the
    /// directory once the refresh is in. ADR 2886.
    TrustedLists,
    /// Fetch the revocation status of the focused document's signers from the locations their
    /// certificates name, at the reader's network level ([`crate::revocation_fetch`], RFC 5280
    /// sections 4.2.1.13 and 4.2.2.1).
    ///
    /// **A window act rather than a [`Command`] although it ends in one**, for
    /// [`Self::TrustedLists`]' reason: the transmission is a host's, the question at `ask` is a
    /// window's dialogue, and what crosses is [`viewer_core::Command::RevocationMaterial`] for
    /// each answer. ADR 4216.
    FetchRevocation,
    /// Write what [`Self::FetchRevocation`] fetched into the focused document's §12.8.4.3 store,
    /// by the save that follows.
    ///
    /// A window act for [`Self::OpenDocument`]'s reason: the file the save is written to is the
    /// window's, and what crosses is [`viewer_core::Command::SaveRevocation`]. ADR 4216.
    SaveRevocation,
    /// Ask where a copy of the document with what the person added goes, and write it there (ADR
    /// 10842 point 2). A window act because the question is a dialogue of the window's own.
    SaveCopy,
    /// The dialogue of *Save a Clean Copy…* ([`crate::clean::Choosing`]), and then the one for its place.
    /// No key states it; the *File* menu does (ADR 11330).
    CleanCopy,
    /// The dialogue of *Make Smaller…* ([`crate::smaller::Making`]), and then the one for its place. No key
    /// states it; the *Document* menu does (ADR 11586).
    MakeSmaller,
    /// The dialogue of *Save a Copy with a Password…* ([`crate::locked::Told::asked`]), and then the one
    /// for its place. No key states it; the *File* menu does (ADR 11375).
    LockedCopy,
    /// The dialogue of *Save a Copy for Certain People…* ([`crate::for_people::Choosing::asked`]), one step
    /// after another, and then the one for its place. No key states it; the *File* menu does (ADR 11547).
    CopyForPeople,
    /// The same for *Save a Copy without a Password…*.
    UnlockedCopy,
    /// Open the next of the document's signatures' signed revisions in a tab of its own, titled
    /// with the signature and read-only (`doc/questions/A1198`, ADR 3992).
    ///
    /// **A window act rather than a [`Command`] although it ends in one**, for
    /// [`Self::OpenDocument`]'s reason: the tab and its name are the strip's to hand out, and what
    /// crosses is [`viewer_core::Command::OpenSignedRevision`] under the name the strip reserved.
    /// Each press takes the next signature in [`viewer_core::Query::Signatures`]' order, wrapping
    /// round to the first.
    SignedRevision,
    /// Begin one of §7.11.4's three file commands: the window's dialogue for it, a chooser or a
    /// list of names, whose answer is [`crate::attaching::read_to_attach`] or
    /// [`crate::attaching::detach`] (ADR 8887).
    ///
    /// **A window act rather than a [`Command`] although it ends in one**, for
    /// [`Self::OpenDocument`]'s reason: the file is chosen from the host's filesystem, which the
    /// core never sees (`doc/ui-boundary.md` rule 2). It is the act the menus' three
    /// [`crate::menu::Does::Files`] entries ask for; removing one has a chord as well.
    Files(Files),
    /// Put up the list of every command, in which a person types what they want
    /// ([`crate::command_search`], ADR 10751). It goes away while a presentation is running, as
    /// every other piece of chrome does.
    FindCommand,
    /// Put the keyboard into the field with the page's number, with the number marked, so that
    /// what is typed next and Enter is the page gone to (ADR 11312).
    GoToPage,
}

/// Whether a draw the window has already warned about is still running.
///
/// The fourth thing [`meaning`] needs and the only one that is not about the keyboard: it decides
/// one row, Escape's, and it exists so that **the key never changes meaning without the window
/// having said so first**. [`crate::drawing::Drawing::overlong`] is where a native host gets it;
/// `viewer-ui`'s composing thread answers the same question about a whole frame.
///
/// Not a `bool`, for [`Mode`]'s reason one row over: `meaning(key, shift, mode, true)` at a call
/// site has said nothing about which `true` that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Waiting {
    /// Nothing is being drawn, or nothing has been drawn for long enough to say so.
    #[default]
    Nothing,
    /// A draw has outlasted [`crate::drawing::WARN`] and the window is showing
    /// [`crate::status::still_drawing`].
    Warned,
}

/// What a key press means, once it has reached the page.
///
/// Two variants because a key table has two kinds of row in it, and collapsing them would cost the
/// thing that makes this checkable: a [`Meaning::Send`] is complete from the key alone and every
/// host dispatches it identically, while a [`Meaning::Window`] names a job whose *doing* differs in
/// every host and whose *meaning* does not.
#[derive(Debug)]
pub enum Meaning {
    /// A message to [`viewer_core`], complete from the key alone.
    Send(Command),
    /// A job the window finishes from its own state.
    Window(WindowAct),
}

/// How far the arrow keys move the view, in **logical** pixels.
///
/// A choice, and a small one deliberately: about a fifteenth of a fitted A4 page, so that holding
/// the key reads as scrolling rather than as jumping. It is the number `viewer-ui` has used since
/// it had arrow keys, kept because nothing argues for another and a changed number is a changed
/// feel with no reason attached.
pub const SCROLL_STEP: f32 = 60.0;

/// §12.5.6.10's highlight colour, which the standard states nowhere.
///
/// Table 166's `/C` "carries what a processor was told" and no clause says what to tell it, so this
/// is a documented choice: a soft yellow, because that is what a highlighter is.
pub const HIGHLIGHT: [f32; 3] = [1.0, 0.9, 0.2];

/// §12.5.6.10's strike-out colour, on the same footing as [`HIGHLIGHT`] and for the same reason.
pub const STRIKE_OUT: [f32; 3] = [0.85, 0.15, 0.15];

/// §12.5.6.10's underline colour, and its wavy underline's, on the same footing as [`HIGHLIGHT`]: a
/// blue, so that it is told from the strike-out and from the page's own black lines.
pub const UNDERLINE: [f32; 3] = [0.1, 0.35, 0.8];

/// The magnification a page has its actual size at: logical pixels for each point.
///
/// A logical pixel is a ninety-sixth of an inch by the convention of every system this program runs
/// on, and a point a seventy-second (§8.3.2.3), so a page drawn at 96/72 has on the screen the size
/// it has on paper — as nearly as the display tells the truth about its own size.
pub const ACTUAL_SIZE: f32 = 96.0 / 72.0;

/// §12.5.6.10's markup of the words marked, in its colour.
#[must_use]
pub const fn markup(kind: Markup) -> Command {
    let colour = match kind {
        Markup::Highlight => HIGHLIGHT,
        Markup::StrikeOut => STRIKE_OUT,
        Markup::Underline | Markup::Squiggly => UNDERLINE,
    };
    Command::Edit(Edit::Markup { kind, colour })
}

/// The magnification changed about the middle of the window: a keyboard names no point.
const fn zoomed(zoom: Zoom) -> Meaning {
    Meaning::Send(Command::Zoom { zoom, at: None })
}

/// What a press means, or nothing for a key this program does not bind.
///
/// `system` answers for the four keys the systems do not agree about ([`System`]).
///
/// [`Modifiers::ctrl`] chooses the table: with Control down the answer is [`ctrl_meaning`]'s and a key
/// that has no row there means nothing at all; [`Modifiers::alt`] does the same with its four rows.
/// Without either, [`Modifiers::shift`] answers §12.5.1's tab
/// key and the print job, `mode` answers §12.4.4.2's arrow keys and Table 29's chrome, and
/// `waiting` answers the third of Escape's three rows.
///
/// **A host calls this only for a press that reached the page.** A field being typed into, an open
/// find bar and a modal card each take the keyboard first, and which of them has it is the host's
/// own question.
#[must_use]
pub fn meaning(
    system: System,
    key: Key,
    held: Modifiers,
    mode: Mode,
    waiting: Waiting,
) -> Option<Meaning> {
    let presenting = matches!(mode, Mode::Presenting);
    let warned = matches!(waiting, Waiting::Warned);
    if held.alt {
        return alt_meaning(key, held, mode);
    }
    if held.ctrl {
        return ctrl_meaning(system, key, held, mode);
    }
    let shift = held.shift;
    Some(match key {
        // §12.5.1: "Interactive PDF processors may permit the user to navigate through the
        // annotations on a page by using the keyboard (in particular, the tab key)." The only key
        // in the standard with a job attached, and Shift is the only thing separating the two
        // directions because winit reports one key for both.
        Key::Tab => Meaning::Send(Command::Focused(if shift {
            FocusMove::Previous
        } else {
            FocusMove::Next
        })),
        // The window's history of views, on the arrows that turn pages and on Shift, the one
        // modifier this table reads: no clause names a key for it, or keeps a history at all, and
        // a turn and a step along the history both move the reader back or on (ADR 2805).
        Key::Left if shift => Meaning::Send(Command::History(Retrace::Back)),
        Key::Right if shift => Meaning::Send(Command::History(Retrace::Forward)),
        Key::Right | Key::PageDown | Key::Space => Meaning::Send(Command::GoTo(PageTarget::Next)),
        // Enter presses a push-button §12.5.1's focus is on, which a host asks
        // `crate::pressed` about before this table; with none focused there is nothing on the
        // page for the key to press, and turning a page on it would be a second Space.
        // `g`, the comma and three of the digits are bound with Control alone, `q` with
        // Alt, and `x` in the list of pages alone.
        Key::Enter | Key::G | Key::Q | Key::X | Key::One | Key::Two | Key::Nine | Key::Comma => {
            return None;
        }
        Key::Left | Key::PageUp => Meaning::Send(Command::GoTo(PageTarget::Previous)),
        // §12.4.4.2's "arrow key press" while a presentation is running, and the view's own
        // movement otherwise. A presented page fills the screen, so nothing is lost either way.
        Key::Down if presenting => Meaning::Send(Command::GoTo(PageTarget::Next)),
        Key::Up if presenting => Meaning::Send(Command::GoTo(PageTarget::Previous)),
        Key::Down => Meaning::Window(WindowAct::ScrollBy(SCROLL_STEP)),
        Key::Up => Meaning::Window(WindowAct::ScrollBy(-SCROLL_STEP)),
        Key::Home => Meaning::Send(Command::GoTo(PageTarget::First)),
        Key::End => Meaning::Send(Command::GoTo(PageTarget::Last)),
        // No anchor on any of the three: a keyboard names no point, so the core magnifies about
        // the viewport's centre.
        Key::Plus | Key::Equals => zoomed(Zoom::In),
        Key::Minus => zoomed(Zoom::Out),
        Key::Zero => zoomed(Zoom::FitPage),
        Key::W => Meaning::Window(WindowAct::FitControls),
        // ISO 19005's conversion on Shift, for `Print`'s reason below: `A` unshifted selects
        // everything and has since this table existed, the standard names no key for either, and
        // Shift is the one modifier this table reads (ADR 1954).
        Key::A if shift => Meaning::Window(WindowAct::Archive),
        Key::A => Meaning::Send(Command::Select(Selection::All)),
        // Full screen first, then the draw the window has warned about, then the text selection.
        // All three are documented choices and the module documentation has the argument for
        // each — including why the warning's row is *below* full screen rather than above it.
        Key::Escape if presenting => Meaning::Window(WindowAct::LeaveFullScreen),
        Key::Escape if warned => Meaning::Window(WindowAct::AbortDrawing),
        // A conversion's stop on Shift, for `Print`'s reason: Escape unshifted keeps its meaning,
        // and the window falls back to it where no conversion runs (ADR 4442).
        Key::Escape if shift => Meaning::Window(WindowAct::StopArchive),
        Key::Escape => Meaning::Send(Command::Select(Selection::None)),
        // §10.8.3's simulation, on the letter it is named after and on Shift for `Print`'s
        // reason: unshifted `S` is `Command::Save` and has been since this table existed, and
        // the clause names no key at all.
        Key::S if shift => Meaning::Window(WindowAct::Separations),
        // §14.11.2.2's guidelines, on the first letter of "boundaries" and on no modifier: the
        // clause names no key, and nothing else binds `b` (ADR 2440).
        Key::B => Meaning::Window(WindowAct::Guidelines),
        Key::S => Meaning::Send(Command::Save),
        Key::Z => Meaning::Send(Command::Undo),
        Key::Y => Meaning::Send(Command::Redo),
        // §12.5.6.10 over what is selected. The fourth subtype, the wavy underline, stands in the
        // menus alone: a key a person has to learn for the seldom one is no use to them.
        Key::H => Meaning::Send(markup(Markup::Highlight)),
        Key::K => Meaning::Send(markup(Markup::StrikeOut)),
        Key::U => Meaning::Send(markup(Markup::Underline)),
        Key::J => Meaning::Send(markup(Markup::Squiggly)),
        Key::N => Meaning::Window(WindowAct::Note),
        Key::C => Meaning::Window(WindowAct::Copy),
        // **Shift and P rather than Control and P, and it is a choice this table had already
        // made.** The standard names no key for printing at all, and the module documentation
        // above states why no modifier but Shift reaches here: by the time a press has got past
        // the chrome, the widget that would have wanted Control has had it. `P` unshifted is
        // §12.4.4's presentation and has been since this table existed, so the one key a person
        // expects is the one already spoken for — which leaves Shift, the modifier this table
        // does read, on the letter the job is named after. ADR 1180.
        Key::P if shift => Meaning::Window(WindowAct::Print),
        // F5 is the key every slide program starts on; pressed again, either stops.
        Key::P | Key::F5 => Meaning::Window(WindowAct::Present),
        Key::L => Meaning::Window(WindowAct::NextLayout),
        // The trusted lists fetched, on Shift for `Print`'s reason: `t` unshifted arms
        // §12.5.6.6's free text, and no clause names a key for either. A question this asks is
        // held while a presentation runs (ADR 2309), so the row stays then (ADR 2886).
        Key::T if shift => Meaning::Window(WindowAct::TrustedLists),
        // The revocation status fetched, on Shift for `Print`'s reason: `r` unshifted is the
        // what this document may do. Before the row that takes `r` away while a presentation runs, since
        // the question this asks is held as the trusted lists' is (ADR 4216).
        Key::R if shift => Meaning::Window(WindowAct::FetchRevocation),
        Key::T => Meaning::Window(WindowAct::FreeText),
        // Taking hold of an annotation, on the first letter of "edit" and on no modifier: no
        // clause names a key, and `a`, `m` and `s` — "arrange", "move", "select" — are bound
        // (ADR 8389). Delete deletes what is held, and nothing where nothing is.
        Key::E => Meaning::Window(WindowAct::Arrange),
        Key::Delete => Meaning::Window(WindowAct::DeleteHeld),
        // §12.9's measuring, on the letter it is named after and on no modifier: the clause
        // names no key, and the three letters a measurement could be called after — `m`, `d` for
        // a distance, `u` for units — leave only this one that nothing else binds.
        Key::M => Meaning::Window(WindowAct::Measure),
        // Table 29's `FullScreen` shows "no menu bar, window controls, or any other window
        // visible", so the three keys that ask for chrome ask for nothing while one is running.
        // The flags beside the page are chrome as well.
        Key::D | Key::V | Key::F | Key::Slash | Key::O | Key::Question | Key::R | Key::F3
            if presenting =>
        {
            return None;
        }
        // The places changed after a signature, on the first letter of "different" and on Shift for
        // the one before: no clause names a key (ADR 11508).
        Key::D => Meaning::Window(WindowAct::ChangedPlace { backward: shift }),
        // What was signed, on the first letter of "version" and for as long as it is held: `s` for
        // "signed" saves (ADR 11509).
        Key::V => Meaning::Window(WindowAct::AsSigned(Hold::Begun)),
        Key::F | Key::Slash => Meaning::Window(WindowAct::Find),
        Key::O if shift => Meaning::Window(WindowAct::SignedRevision),
        Key::O => Meaning::Window(WindowAct::Panel),
        Key::Question => Meaning::Window(WindowAct::Notices),
        // The menu is chrome too, and for `Question`'s reason it asks for nothing while a
        // presentation is running — the row above puts `R` in that list.
        Key::R => Meaning::Window(WindowAct::Restrictions),
        Key::F3 => Meaning::Window(WindowAct::FindAgain { backward: shift }),
        // The side panel's key is each system's own, and the other systems' mean nothing here.
        Key::F4 | Key::F7 | Key::F9 => {
            if presenting || key != system.side_panel_key() {
                return None;
            }
            Meaning::Window(WindowAct::Panel)
        }
    })
}

/// What a press with Alt held down means: four rows, and nothing for any other key.
///
/// The arrows step back and forward along the views as they do in a browser and in every system's
/// file manager, and Enter shows what is known about the document, which is what Windows, GNOME and
/// KDE show a file's properties with (ADR 10756). Q puts up the search for a command, which is where
/// another PDF program has it too (ADR 10751). With Control as well it is another program's
/// chord, or a character a keyboard writes with both.
fn alt_meaning(key: Key, held: Modifiers, mode: Mode) -> Option<Meaning> {
    if held.ctrl || held.shift {
        return None;
    }
    match key {
        Key::Left => Some(Meaning::Send(Command::History(Retrace::Back))),
        Key::Right => Some(Meaning::Send(Command::History(Retrace::Forward))),
        Key::Enter if matches!(mode, Mode::Reading) => {
            Some(Meaning::Window(WindowAct::ShowPanel(crate::Tab::Document)))
        }
        // Chrome, which a presentation shows none of (Table 29's `FullScreen`).
        Key::Q if matches!(mode, Mode::Reading) => Some(Meaning::Window(WindowAct::FindCommand)),
        _ => None,
    }
}

/// What a press with Control held down means, which is a table of its own.
///
/// # Why these rows and no others
///
/// Every row here is an operation this program **already performs**, given the key a person
/// pressing Control expects it on. Nothing was invented to fill the table: a binding for a verb
/// that does not exist would be a key that appears to do nothing, which is why Ctrl + O arrived
/// with the chooser it opens rather than before it (ADR 1275).
///
/// Most of them already had an unmodified key and keep it: a table four windows agree about is not
/// improved by taking a binding away from the people using it, and what Control adds is the key
/// everything else on the desktop uses for the same job (ADR 10756).
///
/// **Shift changes a row only where it is written here**: redoing beside undoing, the search
/// backwards beside the search, and three rows that are commands of their own. Ctrl + Shift + A
/// opens the archive's three steps, on Shift + A's key with Control added (ADRs 1985, 11667); Ctrl +
/// Shift + R saves what Shift + R fetched (ADR 4216); Ctrl + Shift + P is the preferences, beside
/// the comma every other program has them on. Ctrl + Shift + D means nothing. Everywhere else a
/// person holding a third key down has not asked for another meaning, and on many keyboards `+` is
/// written with Shift.
///
/// # And a key with no row means nothing
///
/// This function answers `None` rather than falling through to [`meaning`]'s table, and that is
/// the change ADR 1192 is about. A Control this program does not bind is a press addressed to
/// something else, and a window that answered Ctrl + T by arming §12.5.6.6's drag would be acting
/// on a keystroke aimed past it.
///
/// Table 29's `FullScreen` shows "no menu bar, window controls, or any other window visible", so
/// the find bar's row is taken away while a presentation is running, exactly as its unmodified
/// key is.
#[must_use]
pub fn ctrl_meaning(system: System, key: Key, held: Modifiers, mode: Mode) -> Option<Meaning> {
    let (actual_size, whole_page) = system.size_keys();
    Some(match key {
        Key::Z if held.shift => Meaning::Send(Command::Redo),
        Key::Z => Meaning::Send(Command::Undo),
        Key::Y => Meaning::Send(Command::Redo),
        Key::Plus | Key::Equals => zoomed(Zoom::In),
        Key::Minus => zoomed(Zoom::Out),
        Key::Two => zoomed(Zoom::FitWidth),
        _ if key == actual_size => zoomed(Zoom::Scale(ACTUAL_SIZE)),
        _ if key == whole_page => zoomed(Zoom::FitPage),
        Key::Home => Meaning::Send(Command::GoTo(PageTarget::First)),
        Key::End => Meaning::Send(Command::GoTo(PageTarget::Last)),
        // What GNOME's own viewers turn a page with (`doc/products/menu-map-gnome.md`). The other
        // systems' programs share no chord for it (ADR 11248).
        Key::Left if matches!(system, System::Gnome) => {
            Meaning::Send(Command::RotateView(RotateView::Left))
        }
        Key::Right if matches!(system, System::Gnome) => {
            Meaning::Send(Command::RotateView(RotateView::Right))
        }
        Key::C => Meaning::Window(WindowAct::Copy),
        // Where the copy goes is asked in a dialogue, which goes away while a presentation is running.
        Key::S if held.shift => {
            if matches!(mode, Mode::Presenting) {
                return None;
            }
            Meaning::Window(WindowAct::SaveCopy)
        }
        Key::S => Meaning::Send(Command::Save),
        // §7.6.4.2's bit 3 is asked by the message this act sends once the window knows what
        // sheet the person chose; the key names the job (ADR 1180).
        // The preferences dialogue on the letter it is named after, with Control and Shift as the
        // archive dialogue's row has them, and gone while a presentation runs for that row's reason
        // (ADR 4191). Before Print's row, which takes every other Control + P.
        Key::P if held.shift => {
            if matches!(mode, Mode::Presenting) {
                return None;
            }
            Meaning::Window(WindowAct::Preferences)
        }
        Key::P => Meaning::Window(WindowAct::Print),
        // What browsers open a closed tab again with, and gone with the tabs while a presentation runs.
        Key::T if held.shift && !matches!(mode, Mode::Presenting) => {
            Meaning::Window(WindowAct::Remembered(crate::remembered::Wants::ReopenTab))
        }
        // These rows go away while a presentation is running, and for one reason: Table 29's
        // `FullScreen` shows "no menu bar, window controls, or any other window visible", so the
        // find bar and the strip of open documents are both chrome the clause takes away — and a
        // key whose only effect is on something nobody can see is a key with no effect
        // (ADRs 1192, 1264).
        // The panel, the preferences and the file command go with them, for the archive dialogue's
        // reason below.
        Key::F
        | Key::G
        | Key::L
        | Key::N
        | Key::Tab
        | Key::W
        | Key::O
        | Key::D
        | Key::Comma
        | Key::Delete
            if matches!(mode, Mode::Presenting) =>
        {
            return None;
        }
        Key::F => Meaning::Window(WindowAct::Find),
        // The page's number typed: GNOME's own viewers have it on this letter, and the other systems'
        // programs mostly on `n` with Shift (`doc/products/menus-compared.md`).
        Key::L if matches!(system, System::Gnome) && !held.shift => {
            Meaning::Window(WindowAct::GoToPage)
        }
        Key::N if !matches!(system, System::Gnome) && held.shift => {
            Meaning::Window(WindowAct::GoToPage)
        }
        Key::G => Meaning::Window(WindowAct::FindAgain {
            backward: held.shift,
        }),
        Key::Comma => Meaning::Window(WindowAct::Preferences),
        // Two conventional bindings this program's tab strip earns, on ADR 1192's rule: a
        // modifier this program binds is one it has a row for, and these are the two rows a
        // window holding more than one document needs (ADR 1264).
        Key::Tab => Meaning::Window(WindowAct::NextDocument),
        Key::W => Meaning::Window(WindowAct::CloseDocument),
        // The key every desktop opens a file on, now that a window has a place to put a second
        // document: a new tab beside the one showing. A chooser is a window of its own, which is
        // what Table 29's `FullScreen` shows none of — so this row goes with the three above while
        // a presentation is running (ADR 1275).
        Key::O => Meaning::Window(WindowAct::OpenDocument),
        // The archive dialogue again, for the row above's reason taken away while a presentation
        // is running: a dialogue is a window of its own, and `quorra`'s card covers the page.
        Key::A if held.shift && !matches!(mode, Mode::Presenting) => {
            Meaning::Window(WindowAct::ChooseArchive)
        }
        Key::A if !held.shift => Meaning::Send(Command::Select(Selection::All)),
        // What Shift + R fetched written into the document, on that key with Control added as the
        // archive dialogue's row adds it to Shift + A; Control alone with `r` has no row
        // (ADR 4216).
        Key::R if held.shift => Meaning::Window(WindowAct::SaveRevocation),
        // With Shift the page in front goes, as in other editors (ADR 10756).
        Key::D if held.shift => Meaning::Send(Command::Edit(Edit::Pages {
            which: viewer_core::WhichPages::InFront,
            work: viewer_core::PageWork::Delete,
        })),
        // The document's details.
        Key::D => Meaning::Window(WindowAct::ShowPanel(crate::Tab::Document)),
        // §7.11.4's removal of an attached file, on the key that removes the held annotation. It
        // puts up a list to choose from, a window of its own (ADR 8887).
        Key::Delete => Meaning::Window(WindowAct::Files(Files::Detach)),
        _ => return None,
    })
}

/// What every window says when §12.5.6.10's markup key is pressed with nothing selected, and why the
/// menus dim the commands that want a selection.
///
/// The core answers a markup over nothing by doing nothing, which is right and silent, and a
/// person who pressed a key and saw no change has been told nothing at all (trap 5). [`decide`]
/// answers it as [`Decided::Say`], so the four hosts say the one sentence (ADR 2092).
pub const SELECT_FIRST: &str = "Select some text on the page first.";

/// Who has the keyboard when a press reaches the page, which decides whether §12.5.1's focused
/// push-button may take it.
///
/// Not a `bool`, for [`Mode`]'s reason. A toolkit that places its own controls over the page can
/// pass a key on from one of them — GTK hands the window an Enter its entry did not use — and that
/// key has already been the control's, so it does not press a button the page's focus is on as
/// well. Which widget holds the keyboard is the toolkit's to know; what follows from it is here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keyboard {
    /// The page has it: a push-button §12.5.1's focus is on takes Space and Enter first.
    #[default]
    Page,
    /// One of the window's own controls has it, and has had the key first.
    Control,
}

/// What a press that reached the page comes to, decided once for every host.
///
/// [`Meaning`] with the decisions every window used to make after it folded in, so that a host's
/// match is what its toolkit does and nothing else (ADR 2092).
#[derive(Debug)]
pub enum Decided {
    /// The push-button §12.5.1's focus is on is pressed: [`Command::Activate`] on its widget.
    ///
    /// **Its own variant rather than a [`Decided::Send`]**, because a window that traces the press
    /// names the field it pressed, and the message alone carries only the widget.
    Activate {
        /// The field the button belongs to, as §14.9.3 shows it.
        name: FieldName,
        /// The widget annotation the focus is on, which the message activates.
        annotation: ObjectId,
    },
    /// The comment §12.5.1's focus is on is opened with Enter: its box is put up with the keyboard in it
    /// ([`crate::noting::Noting::open_on`]), or [`Command::Activate`] where a window has no box.
    Comment(ObjectId),
    /// A message to [`viewer_core`], complete from the key alone.
    Send(Command),
    /// The field §12.5.1's focus is on is given a value: these messages, in this order.
    Fill(Vec<Command>),
    /// The choice field §12.5.1's focus is on shows its options (§12.7.5.4).
    List {
        /// The field.
        name: FieldName,
        /// The widget annotation the focus is on.
        annotation: ObjectId,
        /// Whether the list drops down, which is asked for with [`Command::OpeningList`] first; a
        /// list box's stands on the page already.
        drops: bool,
    },
    /// A job the window finishes from its own state.
    Window(WindowAct),
    /// A sentence the person is owed instead of an effect.
    Say(String),
    /// Nobody knows yet what the press comes to: it is made out of an answer the viewer has not given
    /// ([`crate::answering::NotYet`]), and nothing is done.
    ///
    /// **Its own variant rather than a [`Decided::Say`]**, because this press is still owed: a host whose
    /// viewer is behind a pipe keeps it, in its turn among the commands, and decides it again when the
    /// answer has come. A host that keeps none says [`crate::answering::NOT_ANSWERED_YET`] (ADR 10459).
    NotYet,
    /// Nothing: the key has no meaning here.
    Nothing,
}

/// A press that reached the page, in the order every window asks about one (ADRs 0526, 1357,
/// 2092).
///
/// First whether it operates the field §12.5.1's focus is on ([`crate::pressed`]) — unless
/// one of the window's own controls has the keyboard — and a locked one is said rather than
/// operated (Table 227 bit 1, worded by [`crate::Pressed::note`] as a click on it is); then what
/// the table means by it ([`meaning`]); and last the one check made before a §12.5.6.10 markup is
/// sent: that something is selected for it to mark up, or [`SELECT_FIRST`] is said instead.
///
/// **One function rather than the same twenty lines in four hosts.** Three windows and the C ABI
/// each made these decisions beside the one [`meaning`] they shared, worded the markup's sentence
/// four times and ordered the focused button four times; the fourth copy is where two of them would
/// have stopped agreeing. **Where the viewer has not answered yet** what the focus is on or what is
/// selected, this is [`Decided::NotYet`]: Space on a check box nobody has heard of yet would otherwise
/// turn the page (ADR 10459). What a host keeps is what its toolkit must do with the answer: give the
/// keyboard to where a tab walk landed, scroll its own view, present.
#[must_use]
pub fn decide(
    system: System,
    viewer: &dyn Answering,
    key: Key,
    held: Modifiers,
    mode: Mode,
    waiting: Waiting,
    keyboard: Keyboard,
) -> Decided {
    let focused = match keyboard {
        Keyboard::Page => crate::form::operated_by(viewer, key, held),
        Keyboard::Control => Ok(None),
    };
    match focused {
        Ok(Some(pressed)) => return operated(pressed),
        Ok(None) => {}
        Err(NotYet) => return Decided::NotYet,
    }
    if matches!(
        (key, keyboard, mode),
        (Key::Enter, Keyboard::Page, Mode::Reading)
    ) && held == Modifiers::NONE
        && let Some(comment) = crate::context_menu::focused_comment(viewer)
    {
        return Decided::Comment(comment);
    }
    match meaning(system, key, held, mode, waiting) {
        None => Decided::Nothing,
        Some(Meaning::Window(act)) => Decided::Window(act),
        Some(Meaning::Send(markup @ Command::Edit(Edit::Markup { .. }))) => {
            crate::answering::mark_up(viewer, markup)
        }
        Some(Meaning::Send(command)) => Decided::Send(command),
    }
}

/// What a window does about a key that operated the focused field.
fn operated(pressed: crate::Pressed) -> Decided {
    let said = pressed.note();
    match pressed {
        crate::Pressed::Activates { name, annotation } => Decided::Activate { name, annotation },
        crate::Pressed::Turns {
            annotation,
            clicked: crate::Clicked::Toggles { name, entered, .. },
        } => Decided::Fill(vec![crate::form::turned(
            annotation,
            name.qualified,
            entered,
            None,
        )]),
        crate::Pressed::Selects {
            name,
            option,
            commits,
            held,
        } => {
            // The arrow is held for the edit alone, so that the field's Table 199 `/K` reads
            // Adobe's `event.keyDown` true for this selection (ADRs 1762, 1786).
            let keys = |arrows| {
                Command::Keys(pdf_model::view::Keys {
                    shift: held.shift,
                    modifier: held.ctrl,
                    arrows,
                })
            };
            let field = name.qualified;
            let mut sent = vec![
                keys(true),
                Command::Edit(Edit::SetField {
                    field: field.clone(),
                    value: viewer_core::Entered::Chosen(vec![option]),
                }),
                keys(false),
            ];
            if commits {
                sent.push(Command::CommitField {
                    field,
                    by: viewer_core::Committing::Unstated,
                });
            }
            Decided::Fill(sent)
        }
        crate::Pressed::Lists {
            name,
            annotation,
            drops,
        } => Decided::List {
            name,
            annotation,
            drops,
        },
        crate::Pressed::Turns { .. } | crate::Pressed::Stays | crate::Pressed::ReadOnly { .. } => {
            said.map_or(Decided::Nothing, Decided::Say)
        }
    }
}

/// The message [`WindowAct::ScrollBy`]'s distance comes to in a window whose display scale is
/// `scale`.
///
/// The table states **logical** pixels because it has no display to ask, and
/// [`viewer_core::Command::Scroll`] speaks device ones; every window multiplies by its own scale,
/// which is the one thing it supplies. A C caller is handed the logical distance and scrolls its
/// own view.
#[must_use]
pub fn scroll_by(by: f32, scale: f32) -> Command {
    Command::Scroll {
        dx: 0.0,
        dy: by * scale,
    }
}

/// What a window says when the print key ends the print that stood.
pub const PRINT_ENDED: &str = "the printed page is no longer what this window shows";

/// What a window has to print on when [`WindowAct::Print`] is pressed: the toolkit's part of the
/// print key's decision, stated rather than decided by the host (habit 139, ADR 2157).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Printer {
    /// No printer, and RFC 0004 section 6's preview instead: the pages on the screen are what
    /// would print until the same key ends it. `standing` is whether a print the core let through
    /// stands now.
    Preview {
        /// Whether `Event::Printing` granted a print that has not ended.
        standing: bool,
    },
    /// The toolkit's print dialogue, which opens on `sheet` — the platform's default page setup,
    /// since the person has not been asked yet — and ends the print itself when its job is over.
    Dialogue(viewer_core::Sheet),
}

/// What the print key comes to.
#[derive(Debug)]
pub enum PrintKey {
    /// §7.6.4.2's bit 3 asked: the message to send. The grant is `Event::Printing`.
    Ask(Command),
    /// The print that stands ends: the window sends `Printing::Finish` and lets go of the job as
    /// its toolkit holds it, then says the sentence.
    End(&'static str),
}

/// The print key, decided once for every window (ADRs 1180, 2121, 2157).
///
/// A window with a dialogue asks on the dialogue's sheet. A window with only the preview asks on
/// Table 193's unknown sheet ([`crate::printing::unknown_sheet`]), and the same key ends a print
/// that stands: a window that could enter print intent and not leave it would have taken
/// §8.11.4.5's revert away from the person who asked for the operation.
#[must_use]
pub fn print_key(printer: Printer) -> PrintKey {
    use viewer_core::Printing;
    match printer {
        Printer::Dialogue(sheet) => PrintKey::Ask(Command::Print(Printing::Start(sheet))),
        Printer::Preview { standing: true } => PrintKey::End(PRINT_ENDED),
        Printer::Preview { standing: false } => PrintKey::Ask(Command::Print(Printing::Start(
            crate::printing::unknown_sheet(None),
        ))),
    }
}

/// Where on the keyboard a press was, in the number the platform names a key's position by.
///
/// The second half of what a host translates, for the one case its toolkit's own name for the key
/// is no use: a letter of a layout written in another script ([`latin_letter`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// An XKB keycode — the Linux input layer's code plus eight — which X11 and Wayland both
    /// report beside the keysym, and which is the key's place on the board whatever layout is on.
    Xkb(u32),
    /// A Windows virtual-key code, whose letters `0x41` to `0x5a` name the key a United States
    /// layout writes that letter on, and keep that name under a Cyrillic or Greek layout.
    WindowsVirtualKey(u32),
}

/// The letter the key at `position` writes on a United States layout, among the letters this
/// table binds, or nothing.
///
/// **Why a position and not the letter the toolkit reported.** On a Russian, Greek, Hebrew or
/// Arabic layout the unmodified `o` key reports `щ`, `ο`, `ם` or `خ`, and a table of Latin letters
/// states nothing for any of them — so every letter binding below was lost, silently, on those
/// keyboards (review 2392-Q10). Qt's own XKB translation already answers the same question for a
/// Control chord and for its shortcuts, by looking the keycode up in a Latin layout and, where the
/// reader configured none, in the United States one; this is that last step, taken for an
/// unmodified letter too and taken the same way by every host rather than by one toolkit's rules.
///
/// **What it costs, stated as a choice** (ADR 4139): a reader whose configuration holds a second
/// Latin layout beside the non-Latin one — German beside Russian, say — gets the United States
/// letter at that place, `y` where the German board writes `z`, rather than the German one. The
/// toolkits do not hand a host the reader's other layouts in one shape, and a fixed rule the three
/// windows share is the one a person can learn.
#[must_use]
pub const fn latin_letter(position: Position) -> Option<Key> {
    Some(match position {
        // The Linux input layer's `KEY_*` codes (`linux/input-event-codes.h`), plus XKB's eight.
        Position::Xkb(code) => match code {
            38 => Key::A,
            56 => Key::B,
            54 => Key::C,
            40 => Key::D,
            26 => Key::E,
            41 => Key::F,
            42 => Key::G,
            43 => Key::H,
            44 => Key::J,
            45 => Key::K,
            46 => Key::L,
            58 => Key::M,
            57 => Key::N,
            32 => Key::O,
            33 => Key::P,
            24 => Key::Q,
            27 => Key::R,
            39 => Key::S,
            28 => Key::T,
            30 => Key::U,
            55 => Key::V,
            53 => Key::X,
            25 => Key::W,
            29 => Key::Y,
            52 => Key::Z,
            _ => return None,
        },
        // `VK_A` to `VK_Z` are the ASCII capitals (`winuser.h`).
        Position::WindowsVirtualKey(code) => match code {
            0x41 => Key::A,
            0x42 => Key::B,
            0x43 => Key::C,
            0x44 => Key::D,
            0x45 => Key::E,
            0x46 => Key::F,
            0x47 => Key::G,
            0x48 => Key::H,
            0x4a => Key::J,
            0x4b => Key::K,
            0x4c => Key::L,
            0x4d => Key::M,
            0x4e => Key::N,
            0x4f => Key::O,
            0x50 => Key::P,
            0x51 => Key::Q,
            0x52 => Key::R,
            0x53 => Key::S,
            0x54 => Key::T,
            0x55 => Key::U,
            0x56 => Key::V,
            0x58 => Key::X,
            0x57 => Key::W,
            0x59 => Key::Y,
            0x5a => Key::Z,
            _ => return None,
        },
    })
}

/// Whether a toolkit's character for a press is a letter of a script other than the Latin one —
/// the only case [`latin_letter`] is asked about.
///
/// A Latin letter with a diacritic is *not* such a letter: `é` on a French board is a key of its
/// own, and answering it with whatever Latin letter the United States layout puts at that place
/// would bind a key the reader's layout states something else for.
#[must_use]
pub fn beyond_latin(written: char) -> bool {
    written.is_alphabetic() && !matches!(written, '\0'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}')
}

#[cfg(test)]
mod tests {
    use super::{
        Decided, Key, Keyboard, Meaning, Mode, Modifiers, PRINT_ENDED, PrintKey, Printer,
        SELECT_FIRST, System, Waiting, WindowAct, print_key,
    };
    use pdf_model::view::Markup;
    use viewer_core::{Command, Edit, PageTarget, Retrace, Selection, Viewer};

    /// The table as a window that draws its own controls asks it; the rows that differ by system
    /// have tests of their own.
    fn meaning(key: Key, held: Modifiers, mode: Mode, waiting: Waiting) -> Option<Meaning> {
        super::meaning(System::Plain, key, held, mode, waiting)
    }

    /// [`super::decide`] for that same window.
    fn decide(
        viewer: &Viewer,
        key: Key,
        held: Modifiers,
        mode: Mode,
        waiting: Waiting,
        keyboard: Keyboard,
    ) -> Decided {
        super::decide(System::Plain, viewer, key, held, mode, waiting, keyboard)
    }

    /// The table's three markup rows, §12.5.6.10's, which the check in [`decide`] is for.
    const MARKUP_KEYS: [(Key, Markup); 3] = [
        (Key::H, Markup::Highlight),
        (Key::K, Markup::StrikeOut),
        (Key::U, Markup::Underline),
    ];

    /// The key a United States board writes `o` on is the panel's key under every layout: `щ` on
    /// the Russian one, `ο` on the Greek one (review 2392-Q10).
    #[test]
    fn a_letter_of_another_script_is_the_latin_letter_at_its_place() {
        use super::{Position, beyond_latin, latin_letter};
        assert!(beyond_latin('щ'));
        assert!(beyond_latin('ο'));
        assert!(beyond_latin('ם'));
        assert!(!beyond_latin('o'));
        assert!(!beyond_latin('é'), "a Latin letter is its layout's own key");
        assert!(!beyond_latin('/'));
        assert_eq!(latin_letter(Position::Xkb(32)), Some(Key::O));
        assert_eq!(
            latin_letter(Position::WindowsVirtualKey(0x4f)),
            Some(Key::O)
        );
        // The `i` key, which the table binds nothing to.
        assert_eq!(latin_letter(Position::Xkb(31)), None);
        let held = Modifiers::NONE;
        let panel = meaning(Key::O, held, Mode::Reading, Waiting::Nothing);
        assert!(matches!(panel, Some(Meaning::Window(WindowAct::Panel))));
    }

    /// Every letter [`Key::ALL`] holds has a place on both boards, so no binding is left to a
    /// Latin layout alone.
    #[test]
    fn every_letter_the_table_binds_has_a_place() {
        use super::{Position, latin_letter};
        let xkb: Vec<Key> = (0..256)
            .filter_map(|code| latin_letter(Position::Xkb(code)))
            .collect();
        let windows: Vec<Key> = (0..256)
            .filter_map(|code| latin_letter(Position::WindowsVirtualKey(code)))
            .collect();
        for key in Key::ALL {
            let letter = format!("{key:?}").len() == 1;
            assert_eq!(xkb.contains(key), letter, "{key:?} on an XKB board");
            assert_eq!(windows.contains(key), letter, "{key:?} on a Windows board");
        }
        assert_eq!(xkb.len(), windows.len());
    }

    /// [`Key::ALL`] is the list three hosts are held to, so it has to be the whole enumeration.
    ///
    /// The match is what makes this a check rather than a second hand-written list: a variant
    /// added above and forgotten here fails to compile, and one added to `ALL` twice fails below.
    #[test]
    fn every_key_is_in_the_list_a_host_is_held_to() {
        for key in Key::ALL {
            // Exhaustive on purpose. A new variant lands here as a compile error, which is the
            // only way a list like this stays complete.
            match key {
                Key::A
                | Key::B
                | Key::C
                | Key::D
                | Key::E
                | Key::F
                | Key::G
                | Key::H
                | Key::J
                | Key::K
                | Key::L
                | Key::M
                | Key::N
                | Key::O
                | Key::P
                | Key::Q
                | Key::R
                | Key::S
                | Key::T
                | Key::U
                | Key::V
                | Key::X
                | Key::W
                | Key::Y
                | Key::Z
                | Key::Zero
                | Key::One
                | Key::Two
                | Key::Nine
                | Key::Comma
                | Key::F3
                | Key::F4
                | Key::F5
                | Key::F7
                | Key::F9
                | Key::Plus
                | Key::Minus
                | Key::Equals
                | Key::Slash
                | Key::Question
                | Key::Escape
                | Key::Delete
                | Key::Tab
                | Key::Space
                | Key::Enter
                | Key::Home
                | Key::End
                | Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::PageUp
                | Key::PageDown => {}
            }
        }
        let mut seen: Vec<Key> = Vec::new();
        for key in Key::ALL {
            assert!(!seen.contains(key), "{key:?} is in the list twice");
            seen.push(*key);
        }
        assert_eq!(
            seen.len(),
            53,
            "the list is the enumeration, and no shorter"
        );
    }

    /// Every key in the list means something to a person reading a document on some system.
    ///
    /// The table is what a host is held to, so a key with no meaning at all would be a row the
    /// hosts translate and none can act on.
    #[test]
    fn no_key_this_program_names_is_bound_to_nothing() {
        for key in Key::ALL {
            let held = [
                Modifiers::NONE,
                Modifiers::CTRL,
                Modifiers::ALT,
                Modifiers::CTRL_SHIFT,
            ];
            let bound = System::ALL.iter().any(|system| {
                held.iter().any(|held| {
                    super::meaning(*system, *key, *held, Mode::Reading, Waiting::Nothing).is_some()
                })
            });
            // That one is the list of pages' (`crate::page_choice`).
            assert!(
                bound || *key == Key::X,
                "{key:?} reaches the page and means nothing"
            );
        }
        // Enter alone presses the push-button §12.5.1's focus is on, which `crate::pressed`
        // answers before this table is asked.
        assert!(meaning(Key::Enter, Modifiers::NONE, Mode::Reading, Waiting::Nothing).is_none());
    }

    /// The magnification a system's chord sends, for the four keys the systems differ in.
    fn size(system: System, key: Key) -> Option<viewer_core::Zoom> {
        match super::meaning(
            system,
            key,
            Modifiers::CTRL,
            Mode::Reading,
            Waiting::Nothing,
        ) {
            Some(Meaning::Send(Command::Zoom { zoom, at: None })) => Some(zoom),
            _ => None,
        }
    }

    /// ADR 10756: the two sizes and the side panel are on each system's own keys, and no system
    /// answers another's.
    #[test]
    fn each_system_has_its_own_keys_for_the_sizes_and_the_side_panel() {
        use viewer_core::Zoom;
        for system in System::ALL {
            let (actual, whole, panel) = match system {
                System::Windows | System::Plain => (Key::One, Key::Zero, Key::F4),
                System::Gnome => (Key::Zero, Key::Nine, Key::F9),
                System::Kde => (Key::Zero, Key::Nine, Key::F7),
            };
            assert!(matches!(
                size(system, actual),
                Some(Zoom::Scale(scale)) if (scale - 96.0 / 72.0).abs() < f32::EPSILON
            ));
            assert!(matches!(size(system, whole), Some(Zoom::FitPage)));
            assert!(matches!(size(system, Key::Two), Some(Zoom::FitWidth)));
            let other = [Key::Zero, Key::One, Key::Nine]
                .into_iter()
                .find(|key| *key != actual && *key != whole)
                .expect("three keys and two sizes");
            assert!(
                size(system, other).is_none(),
                "{system:?} answers {other:?}"
            );
            for key in [Key::F4, Key::F7, Key::F9] {
                let meant = super::meaning(
                    system,
                    key,
                    Modifiers::NONE,
                    Mode::Reading,
                    Waiting::Nothing,
                );
                assert_eq!(
                    matches!(meant, Some(Meaning::Window(WindowAct::Panel))),
                    key == panel,
                    "{key:?} on {system:?}"
                );
            }
        }
    }

    /// The chords every other program has, beside our letters (ADR 10756).
    #[test]
    fn the_keys_everybody_knows_work_and_ours_stay() {
        let read = |key, held| format!("{:?}", meaning(key, held, Mode::Reading, Waiting::Nothing));
        for (known, ours) in [
            ((Key::Z, Modifiers::CTRL), (Key::Z, Modifiers::NONE)),
            ((Key::Y, Modifiers::CTRL), (Key::Y, Modifiers::NONE)),
            ((Key::Z, Modifiers::CTRL_SHIFT), (Key::Y, Modifiers::NONE)),
            ((Key::A, Modifiers::CTRL), (Key::A, Modifiers::NONE)),
            ((Key::Plus, Modifiers::CTRL), (Key::Plus, Modifiers::NONE)),
            ((Key::Minus, Modifiers::CTRL), (Key::Minus, Modifiers::NONE)),
            ((Key::Home, Modifiers::CTRL), (Key::Home, Modifiers::NONE)),
            ((Key::End, Modifiers::CTRL), (Key::End, Modifiers::NONE)),
            ((Key::F5, Modifiers::NONE), (Key::P, Modifiers::NONE)),
            ((Key::F4, Modifiers::NONE), (Key::O, Modifiers::NONE)),
            (
                (Key::Comma, Modifiers::CTRL),
                (Key::P, Modifiers::CTRL_SHIFT),
            ),
            ((Key::Left, Modifiers::ALT), (Key::Left, Modifiers::SHIFT)),
            ((Key::Right, Modifiers::ALT), (Key::Right, Modifiers::SHIFT)),
            ((Key::Enter, Modifiers::ALT), (Key::D, Modifiers::CTRL)),
            ((Key::F3, Modifiers::NONE), (Key::G, Modifiers::CTRL)),
            ((Key::F3, Modifiers::SHIFT), (Key::G, Modifiers::CTRL_SHIFT)),
        ] {
            let meant = read(known.0, known.1);
            assert_ne!(meant, "None", "{known:?} means nothing");
            assert_eq!(meant, read(ours.0, ours.1), "{known:?} is not {ours:?}");
        }
        assert!(read(Key::D, Modifiers::CTRL_SHIFT).contains("work: Delete"));
    }

    /// Alt has four rows and every other press with it is somebody else's: a menu's letter, a
    /// character of the layout, a window manager's chord.
    #[test]
    fn alt_binds_four_keys_and_no_other_press_with_it_means_anything() {
        for key in Key::ALL {
            let bound = matches!(key, Key::Left | Key::Right | Key::Enter | Key::Q);
            let meant = meaning(*key, Modifiers::ALT, Mode::Reading, Waiting::Nothing);
            assert_eq!(meant.is_some(), bound, "Alt with {key:?}");
            for (shift, ctrl) in [(true, false), (false, true), (true, true)] {
                let held = Modifiers {
                    shift,
                    ctrl,
                    alt: true,
                };
                assert!(meaning(*key, held, Mode::Reading, Waiting::Nothing).is_none());
            }
        }
        for key in [Key::Enter, Key::Q] {
            assert!(
                meaning(key, Modifiers::ALT, Mode::Presenting, Waiting::Nothing).is_none(),
                "a presentation shows no panel and no list"
            );
        }
    }

    /// §12.4.4.2's arrow keys, and the two rows [`Mode`] exists for.
    ///
    /// The clause gives "[p]ressing an arrow key" as its example of a navigation request and does
    /// so inside the presentation subclause, so the arrows navigate there and move the view here.
    #[test]
    fn the_arrows_move_the_view_while_reading_and_navigate_while_presenting() {
        assert!(matches!(
            meaning(Key::Down, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::ScrollBy(by))) if by > 0.0
        ));
        assert!(matches!(
            meaning(Key::Up, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::ScrollBy(by))) if by < 0.0
        ));
        assert!(matches!(
            meaning(
                Key::Down,
                Modifiers::NONE,
                Mode::Presenting,
                Waiting::Nothing
            ),
            Some(Meaning::Send(Command::GoTo(PageTarget::Next)))
        ));
        assert!(matches!(
            meaning(Key::Up, Modifiers::NONE, Mode::Presenting, Waiting::Nothing),
            Some(Meaning::Send(Command::GoTo(PageTarget::Previous)))
        ));
        // And the other four move between pages either way, so nothing is unreachable.
        for key in [Key::Right, Key::PageDown, Key::Space] {
            for mode in [Mode::Reading, Mode::Presenting] {
                assert!(matches!(
                    meaning(key, Modifiers::NONE, mode, Waiting::Nothing),
                    Some(Meaning::Send(Command::GoTo(PageTarget::Next)))
                ));
            }
        }
    }

    /// Escape clears the selection, and leaves full screen before it does.
    ///
    /// Both are documented choices. The one worth a test is the second: `viewer-ui` exited the
    /// process on this key, so a reader with an unsaved edit could lose it by pressing the key
    /// every other program uses to mean "not that".
    #[test]
    fn escape_leaves_full_screen_first_and_never_leaves_the_program() {
        assert!(matches!(
            meaning(
                Key::Escape,
                Modifiers::NONE,
                Mode::Presenting,
                Waiting::Nothing
            ),
            Some(Meaning::Window(WindowAct::LeaveFullScreen))
        ));
        assert!(matches!(
            meaning(
                Key::Escape,
                Modifiers::NONE,
                Mode::Reading,
                Waiting::Nothing
            ),
            Some(Meaning::Send(Command::Select(Selection::None)))
        ));
    }

    /// Escape's third row: it stops a draw the window has warned about, and nothing else changes.
    ///
    /// Three things are asserted because three could go wrong separately: the abort is offered
    /// while the warning is up, the selection is still what Escape means when it is not, and a
    /// presentation still leaves full screen — Table 29's `FullScreen` shows "no menu bar, window
    /// controls, or any other window visible", so the sentence offering this key is not on the
    /// screen there and the key may not act on it.
    #[test]
    fn escape_stops_a_draw_only_while_the_window_is_saying_that_it_can() {
        assert!(matches!(
            meaning(Key::Escape, Modifiers::NONE, Mode::Reading, Waiting::Warned),
            Some(Meaning::Window(WindowAct::AbortDrawing))
        ));
        assert!(matches!(
            meaning(
                Key::Escape,
                Modifiers::NONE,
                Mode::Reading,
                Waiting::Nothing
            ),
            Some(Meaning::Send(Command::Select(Selection::None)))
        ));
        assert!(matches!(
            meaning(
                Key::Escape,
                Modifiers::NONE,
                Mode::Presenting,
                Waiting::Warned
            ),
            Some(Meaning::Window(WindowAct::LeaveFullScreen))
        ));
    }

    /// A draw being warned about changes **one** row, which is the claim [`Waiting`] makes.
    ///
    /// The same shape as the Shift test below it and for the same reason: a state that quietly
    /// moved a second binding would be a key meaning two things with nothing on the screen saying
    /// which, which is exactly what the warning exists to prevent.
    #[test]
    fn the_warning_changes_escape_and_no_other_key() {
        for key in Key::ALL {
            if matches!(key, Key::Escape) {
                continue;
            }
            for mode in [Mode::Reading, Mode::Presenting] {
                assert_eq!(
                    format!(
                        "{:?}",
                        meaning(*key, Modifiers::NONE, mode, Waiting::Nothing)
                    ),
                    format!(
                        "{:?}",
                        meaning(*key, Modifiers::NONE, mode, Waiting::Warned)
                    ),
                    "{key:?} means a second thing while a draw is being warned about"
                );
            }
        }
    }

    /// Table 29's "or any other window visible", applied to the keys that ask for chrome.
    #[test]
    fn a_presentation_shows_no_find_bar_no_panel_and_no_card() {
        for key in [Key::F, Key::Slash, Key::O, Key::Question] {
            assert!(
                meaning(key, Modifiers::NONE, Mode::Presenting, Waiting::Nothing).is_none(),
                "{key:?} asks for chrome that Table 29's FullScreen forbids"
            );
            assert!(
                meaning(key, Modifiers::NONE, Mode::Reading, Waiting::Nothing).is_some(),
                "{key:?} still means something in a window that has chrome"
            );
        }
    }

    /// Control binds the four operations this program has, on the keys a desktop uses for them.
    ///
    /// Each of the four is an operation that already existed with no conventional key reaching
    /// it: §7.5.6's save, §14.8.2.5's copy, the print job ADR 1180 built and the find bar. What
    /// makes this a test rather than a list is the pairing with the one below it — these four
    /// mean something and every other key means nothing, which is the whole of ADR 1192's rule.
    #[test]
    fn control_binds_the_operations_this_program_already_performs() {
        assert!(matches!(
            meaning(Key::C, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Copy))
        ));
        assert!(matches!(
            meaning(Key::S, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Save))
        ));
        assert!(matches!(
            meaning(Key::P, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Print))
        ));
        assert!(matches!(
            meaning(Key::F, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Find))
        ));
        // Shift with Control and P is the preferences dialogue, on the archive dialogue's rule of
        // Control and Shift on the letter a dialogue is named after (ADRs 1985, 4191).
        assert!(matches!(
            meaning(
                Key::P,
                Modifiers::CTRL_SHIFT,
                Mode::Reading,
                Waiting::Nothing
            ),
            Some(Meaning::Window(WindowAct::Preferences))
        ));
        // Table 29's `FullScreen` shows "no menu bar, window controls, or any other window
        // visible", so the find bar's row goes with its unmodified key.
        assert!(meaning(Key::F, Modifiers::CTRL, Mode::Presenting, Waiting::Nothing).is_none());
    }

    /// The two rows a window holding more than one document needs, and what they are not.
    ///
    /// Both are conventional bindings for an operation this program can now perform, which is
    /// ADR 1192's own test for a Control row. The pairing that matters is with the unmodified
    /// keys: §12.5.1's tab key moves the focus between a page's widgets and `w` is the
    /// magnification every §12.7 control fits at, and neither changes because a second document
    /// is open. ADR 1264.
    #[test]
    fn control_moves_between_documents_and_closes_one() {
        assert!(matches!(
            meaning(Key::Tab, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::NextDocument))
        ));
        assert!(matches!(
            meaning(Key::W, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::CloseDocument))
        ));
        assert!(matches!(
            meaning(Key::Tab, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Focused(
                viewer_core::FocusMove::Next
            )))
        ));
        assert!(matches!(
            meaning(Key::W, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::FitControls))
        ));
        for key in [Key::Tab, Key::W] {
            assert!(
                meaning(key, Modifiers::CTRL, Mode::Presenting, Waiting::Nothing).is_none(),
                "the strip is chrome Table 29's FullScreen takes away, and so are its keys"
            );
        }
    }

    /// Ctrl + O asks for a document, and the unmodified `o` is still the panel.
    ///
    /// The pairing is the one the test above holds for Tab and `w`: a Control row is added for an
    /// operation this program performs, and the key without Control keeps what it meant. And a
    /// chooser is a window, which Table 29's `FullScreen` shows none of. ADR 1275.
    #[test]
    fn control_o_opens_a_document_and_o_is_still_the_panel() {
        assert!(matches!(
            meaning(Key::O, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::OpenDocument))
        ));
        assert!(matches!(
            meaning(Key::O, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Panel))
        ));
        assert!(
            meaning(Key::O, Modifiers::CTRL, Mode::Presenting, Waiting::Nothing).is_none(),
            "a chooser is another window, and FullScreen shows none"
        );
    }

    /// Shift + R fetches the signers' revocation status and Ctrl + Shift + R saves what was fetched
    /// into the document; `r` alone is still what this document may do and Ctrl + R means nothing
    /// (ADR 4216).
    #[test]
    fn shift_r_fetches_the_revocation_status_and_control_saves_it() {
        let both = Modifiers::CTRL_SHIFT;
        for mode in [Mode::Reading, Mode::Presenting] {
            assert!(matches!(
                meaning(Key::R, Modifiers::SHIFT, mode, Waiting::Nothing),
                Some(Meaning::Window(WindowAct::FetchRevocation))
            ));
        }
        assert!(matches!(
            meaning(Key::R, both, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::SaveRevocation))
        ));
        assert!(matches!(
            meaning(Key::R, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Restrictions))
        ));
        assert!(meaning(Key::R, Modifiers::NONE, Mode::Presenting, Waiting::Nothing).is_none());
        assert!(meaning(Key::R, Modifiers::CTRL, Mode::Reading, Waiting::Nothing).is_none());
    }

    /// Ctrl + Shift + A puts the archive dialogue up again, Shift + A still converts, and Ctrl + A
    /// alone selects everything (ADRs 1985, 10756).
    #[test]
    fn control_and_shift_a_chooses_the_conversion_again() {
        let both = Modifiers::CTRL_SHIFT;
        assert!(matches!(
            meaning(Key::A, both, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::ChooseArchive))
        ));
        assert!(matches!(
            meaning(Key::A, Modifiers::SHIFT, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Archive))
        ));
        assert!(matches!(
            meaning(Key::A, Modifiers::CTRL, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Select(Selection::All)))
        ));
        assert!(
            meaning(Key::A, both, Mode::Presenting, Waiting::Nothing).is_none(),
            "a chooser is another window, and FullScreen shows none"
        );
    }

    /// A Control this program does not bind means **nothing**, and never the unmodified row.
    ///
    /// The defect this is written against: all three hosts discarded Control before asking, so
    /// Ctrl + P entered §12.4.4's presentation and Ctrl + X armed whatever bare `x` meant. A
    /// press with a modifier this program has no row for is addressed to something else — a
    /// window manager, a toolkit accelerator — and answering it is a window acting on a
    /// keystroke aimed past it. ADR 1192.
    #[test]
    fn a_control_this_table_does_not_bind_falls_through_to_nothing() {
        for key in Key::ALL {
            if matches!(
                key,
                Key::A
                    | Key::C
                    | Key::D
                    | Key::Delete
                    | Key::S
                    | Key::P
                    | Key::F
                    | Key::G
                    | Key::Tab
                    | Key::W
                    | Key::O
                    | Key::Y
                    | Key::Z
                    | Key::Plus
                    | Key::Equals
                    | Key::Minus
                    | Key::Zero
                    | Key::One
                    | Key::Two
                    | Key::Comma
                    | Key::Home
                    | Key::End
            ) {
                continue;
            }
            for mode in [Mode::Reading, Mode::Presenting] {
                for waiting in [Waiting::Nothing, Waiting::Warned] {
                    assert!(
                        meaning(*key, Modifiers::CTRL, mode, waiting).is_none(),
                        "{key:?} with Control means the unmodified thing"
                    );
                }
            }
        }
    }

    /// §12.9's measuring is a key of its own, and pressing it changes nothing about the page.
    ///
    /// The mode is a [`WindowAct`] because §12.9 states no state for a viewer to be in: the
    /// clause is arithmetic and formatting, and where the two points come from is a gesture.
    #[test]
    fn the_measuring_key_names_a_mode_and_sends_no_message() {
        assert!(matches!(
            meaning(Key::M, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Measure))
        ));
        assert!(
            matches!(
                meaning(Key::M, Modifiers::NONE, Mode::Presenting, Waiting::Nothing),
                Some(Meaning::Window(WindowAct::Measure))
            ),
            "a measurement is not chrome Table 29 forbids: nothing appears over the page"
        );
    }

    /// Shift with Escape stops a conversion while reading; presenting, Escape leaves full screen
    /// whichever is held (ADR 4442).
    #[test]
    fn shift_with_escape_stops_a_conversion_while_reading() {
        let shifted = |mode| meaning(Key::Escape, Modifiers::SHIFT, mode, Waiting::Nothing);
        assert!(matches!(
            shifted(Mode::Reading),
            Some(Meaning::Window(WindowAct::StopArchive))
        ));
        assert!(matches!(
            shifted(Mode::Presenting),
            Some(Meaning::Window(WindowAct::LeaveFullScreen))
        ));
    }

    /// Shift changes three rows, and they are named here so that a fourth cannot arrive quietly.
    ///
    /// §12.5.1's tab key is the first: the clause gives it a direction and winit reports one key
    /// for both, so the modifier is the only thing separating them. The second is `P`, where the
    /// letter a print job is named after was already §12.4.4's presentation — the argument is at
    /// the binding and in ADR 1180. The third is `S`, where §10.8.3's simulation meets
    /// `Command::Save` on the same letter (ADR 1228), and `T`, where the trusted lists' fetch meets
    /// §12.5.6.6's free text (ADR 2886). The arrows that turn pages step along the
    /// window's history of views when shifted (ADR 2805). Every other key means one thing, and the
    /// loop below is what keeps that true: a row that started reading Shift without saying so
    /// fails here.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one assertion per key Shift separates, and the loop that holds every other key \
                  to one meaning"
    )]
    fn shift_separates_the_tab_key_the_print_job_the_separation_simulation_and_the_lists() {
        assert!(matches!(
            meaning(Key::Tab, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Focused(
                viewer_core::FocusMove::Next
            )))
        ));
        assert!(matches!(
            meaning(Key::Tab, Modifiers::SHIFT, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Focused(
                viewer_core::FocusMove::Previous
            )))
        ));
        assert!(matches!(
            meaning(Key::P, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Present))
        ));
        assert!(matches!(
            meaning(Key::P, Modifiers::SHIFT, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Print))
        ));
        assert!(matches!(
            meaning(Key::S, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Save))
        ));
        assert!(matches!(
            meaning(Key::S, Modifiers::SHIFT, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Separations))
        ));
        // §14.11.2.2's guidelines on `b`, with or without Shift (ADR 2440).
        for held in [Modifiers::NONE, Modifiers::SHIFT] {
            assert!(matches!(
                meaning(Key::B, held, Mode::Reading, Waiting::Nothing),
                Some(Meaning::Window(WindowAct::Guidelines))
            ));
        }
        assert!(matches!(
            meaning(Key::A, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Send(Command::Select(Selection::All)))
        ));
        assert!(matches!(
            meaning(Key::A, Modifiers::SHIFT, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Archive))
        ));
        // The trusted lists' fetch on Shift + T, in both modes, and §12.5.6.6's free text on `t`
        // alone (ADR 2886).
        for mode in [Mode::Reading, Mode::Presenting] {
            assert!(matches!(
                meaning(Key::T, Modifiers::NONE, mode, Waiting::Nothing),
                Some(Meaning::Window(WindowAct::FreeText))
            ));
            assert!(matches!(
                meaning(Key::T, Modifiers::SHIFT, mode, Waiting::Nothing),
                Some(Meaning::Window(WindowAct::TrustedLists))
            ));
        }
        // Shift with `o` opens a signature's signed revision and `o` alone the panel; neither
        // means anything while a presentation runs, which shows no other window (ADR 3992).
        assert!(matches!(
            meaning(Key::O, Modifiers::SHIFT, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::SignedRevision))
        ));
        assert!(matches!(
            meaning(Key::O, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
            Some(Meaning::Window(WindowAct::Panel))
        ));
        assert!(meaning(Key::O, Modifiers::SHIFT, Mode::Presenting, Waiting::Nothing).is_none());
        // The window's history of views on the shifted arrows that turn pages, in both modes
        // (ADR 2805).
        for mode in [Mode::Reading, Mode::Presenting] {
            assert!(matches!(
                meaning(Key::Left, Modifiers::SHIFT, mode, Waiting::Nothing),
                Some(Meaning::Send(Command::History(Retrace::Back)))
            ));
            assert!(matches!(
                meaning(Key::Right, Modifiers::SHIFT, mode, Waiting::Nothing),
                Some(Meaning::Send(Command::History(Retrace::Forward)))
            ));
        }
        for key in Key::ALL {
            if matches!(
                key,
                Key::Tab
                    | Key::Escape
                    | Key::F3
                    | Key::P
                    | Key::S
                    | Key::A
                    | Key::D
                    | Key::T
                    | Key::O
                    | Key::R
                    | Key::Left
                    | Key::Right
            ) {
                continue;
            }
            for mode in [Mode::Reading, Mode::Presenting] {
                assert_eq!(
                    format!(
                        "{:?}",
                        meaning(*key, Modifiers::NONE, mode, Waiting::Nothing)
                    ),
                    format!(
                        "{:?}",
                        meaning(*key, Modifiers::SHIFT, mode, Waiting::Nothing)
                    ),
                    "{key:?} means a second thing when shifted, which this table does not state"
                );
            }
        }
    }

    /// The table's answers arrive as the windows' do: Down scrolls, Control + F finds, a Control
    /// the table does not bind means nothing (ADR 1192), and Escape stops a warned draw.
    #[test]
    fn a_press_is_decided_as_every_window_decides_it() {
        let viewer = Viewer::new(800, 1000, 1.0);
        let read =
            |key, held, waiting| decide(&viewer, key, held, Mode::Reading, waiting, Keyboard::Page);
        assert!(matches!(
            read(Key::Down, Modifiers::NONE, Waiting::Nothing),
            Decided::Window(WindowAct::ScrollBy(by)) if by > 0.0
        ));
        assert!(matches!(
            read(Key::F, Modifiers::CTRL, Waiting::Nothing),
            Decided::Window(WindowAct::Find)
        ));
        assert!(matches!(
            read(Key::T, Modifiers::CTRL, Waiting::Nothing),
            Decided::Nothing
        ));
        assert!(matches!(
            read(Key::Escape, Modifiers::NONE, Waiting::Warned),
            Decided::Window(WindowAct::AbortDrawing)
        ));
        assert!(matches!(
            decide(
                &viewer,
                Key::F,
                Modifiers::NONE,
                Mode::Presenting,
                Waiting::Nothing,
                Keyboard::Page,
            ),
            Decided::Nothing
        ));
        assert!(matches!(
            read(Key::Z, Modifiers::NONE, Waiting::Nothing),
            Decided::Send(Command::Undo)
        ));
    }

    /// A markup key with nothing selected is the windows' sentence, never a markup over nothing.
    #[test]
    fn a_markup_with_nothing_selected_is_said_rather_than_sent() {
        let viewer = Viewer::new(800, 1000, 1.0);
        for (key, _) in MARKUP_KEYS {
            match decide(
                &viewer,
                key,
                Modifiers::NONE,
                Mode::Reading,
                Waiting::Nothing,
                Keyboard::Page,
            ) {
                Decided::Say(said) => assert_eq!(said, SELECT_FIRST),
                other => panic!("{key:?} with nothing selected came to {other:?}"),
            }
        }
        // And the table does mean a markup by both, which is what makes the check above reachable.
        for (key, kind) in MARKUP_KEYS {
            assert!(matches!(
                meaning(key, Modifiers::NONE, Mode::Reading, Waiting::Nothing),
                Some(Meaning::Send(Command::Edit(Edit::Markup { kind: sent, .. })))
                    if sent == kind
            ));
        }
    }

    /// The preview's key asks on the unknown sheet and ends what stands; the dialogue's asks on
    /// its own sheet, whatever stands, since the dialogue ends its own job.
    #[test]
    fn the_print_key_asks_or_ends_by_what_the_window_prints_on() {
        use viewer_core::{Printing, Sheet};
        let unknown = crate::printing::unknown_sheet(None);
        assert!(matches!(
            print_key(Printer::Preview { standing: false }),
            PrintKey::Ask(Command::Print(Printing::Start(sheet))) if sheet == unknown
        ));
        assert!(matches!(
            print_key(Printer::Preview { standing: true }),
            PrintKey::End(said) if said == PRINT_ENDED
        ));
        let letter = Sheet {
            media: Some([0.0, 0.0, 612.0, 792.0]),
            ..unknown
        };
        assert!(matches!(
            print_key(Printer::Dialogue(letter)),
            PrintKey::Ask(Command::Print(Printing::Start(sheet))) if sheet == letter
        ));
    }
}
