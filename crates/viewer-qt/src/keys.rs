//! `Qt::Key` numbers, and the one thing this host contributes to its own key bindings.
//!
//! **The mapping is on this side deliberately.** A Qt host could as easily have decided what a key
//! means in C++ and sent a command number; keeping it here is what makes the three hosts
//! comparable, because what a key *means* is this project's reading of §12.5.1 and §12.4.4.2 plus a
//! page of documented choices, and the three hosts should be seen to agree about it in the same
//! kind of code.
//!
//! **That agreement is a value rather than a resemblance** (ADR 0526): a table per host would
//! disagree with the others about the arrow keys, about `f` and about Escape. What is here is a
//! *translation*: a `Qt::Key` becomes a [`viewer_host::Key`] and [`viewer_host::meaning`] says what
//! it means.
//!
//! The cost of that choice is the table below: `Qt::Key` constants written out by hand, because a
//! C++ enumerator is not a Rust one and `cxx` carries no enumeration this crate wants to own. Every
//! value is from `/usr/include/qt6/QtCore/qnamespace.h`.

use viewer_host::Key as Stated;

/// The system whose own chords this window answers and shows: KDE's, whose toolkit Qt is, and
/// Windows' where the same window is built for it.
pub(crate) const SYSTEM: viewer_host::System = if cfg!(windows) {
    viewer_host::System::Windows
} else {
    viewer_host::System::Kde
};

/// `Qt::Key_Escape`.
///
/// Named because `cpp/window.cpp` forwards this one key by number: a `QAction` shortcut consumes
/// it before `keyPressEvent` ever runs, so the find bar's close action is the only place Escape
/// arrives in that window and it hands the key back here rather than deciding for itself.
pub(crate) const ESCAPE: u32 = 0x0100_0000;
/// `Qt::Key_Home`.
const HOME: u32 = 0x0100_0010;
/// `Qt::Key_End`.
const END: u32 = 0x0100_0011;
/// `Qt::Key_Left`.
const LEFT: u32 = 0x0100_0012;
/// `Qt::Key_Up`.
const UP: u32 = 0x0100_0013;
/// `Qt::Key_Right`.
const RIGHT: u32 = 0x0100_0014;
/// `Qt::Key_Down`.
const DOWN: u32 = 0x0100_0015;
/// `Qt::Key_PageUp`.
const PAGE_UP: u32 = 0x0100_0016;
/// `Qt::Key_PageDown`.
const PAGE_DOWN: u32 = 0x0100_0017;
/// `Qt::Key_Tab`, which §12.5.1 names.
const TAB: u32 = 0x0100_0001;
/// `Qt::Key_Backtab`, which is what Qt reports for Shift and Tab together.
const BACKTAB: u32 = 0x0100_0002;
/// `Qt::Key_Space`.
pub(crate) const SPACE: u32 = 0x20;
/// `Qt::Key_Return`, the main keyboard's.
const RETURN: u32 = 0x0100_0004;
/// `Qt::Key_Enter`, which Qt reports for the keypad's.
const ENTER: u32 = 0x0100_0005;
/// `Qt::Key_Plus`.
const PLUS: u32 = 0x2b;
/// `Qt::Key_Minus`.
const MINUS: u32 = 0x2d;
/// `Qt::Key_Equal`.
const EQUAL: u32 = 0x3d;
/// `Qt::Key_Slash`.
const SLASH: u32 = 0x2f;
/// `Qt::Key_Question`.
const QUESTION: u32 = 0x3f;
/// `Qt::Key_0`.
const ZERO: u32 = 0x30;
/// `Qt::Key_A`.
const A: u32 = 0x41;
/// `Qt::Key_B`.
const B: u32 = 0x42;
/// `Qt::Key_C`.
const C: u32 = 0x43;
/// `Qt::Key_D`.
const D: u32 = 0x44;
/// `Qt::Key_E`.
const E: u32 = 0x45;
/// `Qt::Key_Delete`.
const DELETE: u32 = 0x0100_0007;
/// `Qt::Key_F`.
const F: u32 = 0x46;
/// `Qt::Key_G`.
const G: u32 = 0x47;
/// `Qt::Key_U`.
const U: u32 = 0x55;
/// `Qt::Key_V`.
const V: u32 = 0x56;
/// `Qt::Key_X`.
const X: u32 = 0x58;
/// `Qt::Key_1`.
const ONE: u32 = 0x31;
/// `Qt::Key_2`.
const TWO: u32 = 0x32;
/// `Qt::Key_9`.
const NINE: u32 = 0x39;
/// `Qt::Key_Comma`.
const COMMA: u32 = 0x2c;
/// `Qt::Key_F3`.
const F3: u32 = 0x0100_0032;
/// `Qt::Key_F4`.
const F4: u32 = 0x0100_0033;
/// `Qt::Key_F5`.
const F5: u32 = 0x0100_0034;
/// `Qt::Key_F7`.
const F7: u32 = 0x0100_0036;
/// `Qt::Key_F9`.
const F9: u32 = 0x0100_0038;
/// `Qt::Key_H`.
const H: u32 = 0x48;
/// `Qt::Key_J`.
const J: u32 = 0x4a;
/// `Qt::Key_K`.
const K: u32 = 0x4b;
/// `Qt::Key_L`.
const L: u32 = 0x4c;
/// `Qt::Key_M`.
const M: u32 = 0x4d;
/// `Qt::Key_N`.
const N: u32 = 0x4e;
/// `Qt::Key_O`.
const O: u32 = 0x4f;
/// `Qt::Key_P`.
const P: u32 = 0x50;
/// `Qt::Key_R`.
const R: u32 = 0x52;
/// `Qt::Key_S`.
const S: u32 = 0x53;
/// `Qt::Key_T`.
const T: u32 = 0x54;
/// `Qt::Key_W`.
const W: u32 = 0x57;
/// `Qt::Key_Y`.
const Y: u32 = 0x59;
/// `Qt::Key_Q`.
const Q: u32 = 0x51;
/// `Qt::Key_Z`.
const Z: u32 = 0x5a;

/// The key [`viewer_host::keys`] states a meaning for, or nothing for one it does not name.
///
/// Qt reports a letter as its **upper-case** enumerator whatever the Shift key was doing, which is
/// why there is one constant per letter here and two per letter in `viewer-gtk`.
#[must_use]
pub(crate) fn stated(code: u32) -> Option<Stated> {
    Some(match code {
        A => Stated::A,
        B => Stated::B,
        C => Stated::C,
        D => Stated::D,
        E => Stated::E,
        F => Stated::F,
        G => Stated::G,
        U => Stated::U,
        V => Stated::V,
        X => Stated::X,
        ONE => Stated::One,
        TWO => Stated::Two,
        NINE => Stated::Nine,
        COMMA => Stated::Comma,
        F3 => Stated::F3,
        F4 => Stated::F4,
        F5 => Stated::F5,
        F7 => Stated::F7,
        F9 => Stated::F9,
        H => Stated::H,
        J => Stated::J,
        K => Stated::K,
        L => Stated::L,
        M => Stated::M,
        N => Stated::N,
        O => Stated::O,
        P => Stated::P,
        R => Stated::R,
        S => Stated::S,
        T => Stated::T,
        W => Stated::W,
        Y => Stated::Y,
        Z => Stated::Z,
        Q => Stated::Q,
        ZERO => Stated::Zero,
        PLUS => Stated::Plus,
        MINUS => Stated::Minus,
        EQUAL => Stated::Equals,
        SLASH => Stated::Slash,
        QUESTION => Stated::Question,
        ESCAPE => Stated::Escape,
        DELETE => Stated::Delete,
        TAB | BACKTAB => Stated::Tab,
        SPACE => Stated::Space,
        RETURN | ENTER => Stated::Enter,
        HOME => Stated::Home,
        END => Stated::End,
        LEFT => Stated::Left,
        RIGHT => Stated::Right,
        UP => Stated::Up,
        DOWN => Stated::Down,
        PAGE_UP => Stated::PageUp,
        PAGE_DOWN => Stated::PageDown,
        _ => return None,
    })
}

/// The key a press means when Qt's own name for it states nothing: the Latin letter at its place,
/// for a letter of another script, and nothing otherwise.
///
/// Qt reports an unmodified letter on a Russian, Greek, Hebrew or Arabic layout as that layout's
/// letter, `Щ` (`0x0429`) where a United States board writes `O`; its XKB translation looks the
/// Latin letter up only for a Control chord. So [`stated`] answers nothing for every letter row of
/// the table on those keyboards, and this is the second question asked (review 2392-Q10, ADR
/// 4139). `place` is the bridge's: 1 an XKB keycode, 2 a Windows virtual-key code.
#[must_use]
pub(crate) fn at_place(code: u32, place: u8, position: u32) -> Option<Stated> {
    use viewer_host::keys::{beyond_latin, latin_letter};
    let written = char::from_u32(code)?;
    if !beyond_latin(written) {
        return None;
    }
    latin_letter(place_of(place, position)?)
}

/// The bridge's number for a key's place on the board.
const fn place_of(place: u8, position: u32) -> Option<viewer_host::keys::Position> {
    use viewer_host::keys::Position;
    match place {
        1 => Some(Position::Xkb(position)),
        2 => Some(Position::WindowsVirtualKey(position)),
        _ => None,
    }
}

/// The letter or the digit a `Qt::Key` stands for among the letters of the ribbon: itself, and for a
/// keyboard of another script the one at its place ([`at_place`]'s reason, ADR 4139).
pub(crate) fn letter(code: u32, place: u8, position: u32) -> Option<char> {
    // Qt's keys that write nothing are far above the last character.
    let written = char::from_u32(code).filter(|written| written.is_alphanumeric())?;
    if written.is_ascii() {
        return Some(written);
    }
    viewer_host::ribbon::letter_at(place_of(place, position)?)
}

/// The `Qt::Key` a window shows for a key the table states: [`stated`] read backwards, for a
/// menu entry's chord.
#[must_use]
pub(crate) const fn code(key: Stated) -> u32 {
    match key {
        Stated::A => A,
        Stated::B => B,
        Stated::C => C,
        Stated::D => D,
        Stated::E => E,
        Stated::F => F,
        Stated::G => G,
        Stated::U => U,
        Stated::V => V,
        Stated::X => X,
        Stated::One => ONE,
        Stated::Two => TWO,
        Stated::Nine => NINE,
        Stated::Comma => COMMA,
        Stated::F3 => F3,
        Stated::F4 => F4,
        Stated::F5 => F5,
        Stated::F7 => F7,
        Stated::F9 => F9,
        Stated::H => H,
        Stated::J => J,
        Stated::K => K,
        Stated::L => L,
        Stated::M => M,
        Stated::N => N,
        Stated::O => O,
        Stated::P => P,
        Stated::R => R,
        Stated::S => S,
        Stated::T => T,
        Stated::W => W,
        Stated::Y => Y,
        Stated::Z => Z,
        Stated::Q => Q,
        Stated::Zero => ZERO,
        Stated::Plus => PLUS,
        Stated::Minus => MINUS,
        Stated::Equals => EQUAL,
        Stated::Slash => SLASH,
        Stated::Question => QUESTION,
        Stated::Escape => ESCAPE,
        Stated::Delete => DELETE,
        Stated::Tab => TAB,
        Stated::Space => SPACE,
        Stated::Enter => RETURN,
        Stated::Home => HOME,
        Stated::End => END,
        Stated::Left => LEFT,
        Stated::Right => RIGHT,
        Stated::Up => UP,
        Stated::Down => DOWN,
        Stated::PageUp => PAGE_UP,
        Stated::PageDown => PAGE_DOWN,
    }
}

/// Whether Qt's own name for the key already says Shift was held.
///
/// `Qt::Key_Backtab` is what a Qt window reports for Shift and Tab together, so the direction
/// §12.5.1's key moves in can arrive without the modifier state at all — and it has to be folded
/// back in, because [`viewer_host::meaning`] asks the same question of all three hosts.
#[must_use]
pub(crate) const fn shifted_by_name(code: u32) -> bool {
    code == BACKTAB
}

#[cfg(test)]
mod tests {
    use super::{at_place, code, shifted_by_name, stated};

    /// Every key the shared table states has a `Qt::Key` in this host.
    ///
    /// **This is the instrument the level-hosts decision never had** (ADR 0526). The match is
    /// exhaustive over [`viewer_host::Key`], so a binding added to `viewer-host` fails to compile
    /// here until this host says which number produces it, and the assertion then checks that the
    /// *runtime* translation agrees. `viewer-gtk` and `viewer-ui` carry the same test against their
    /// own toolkits.
    ///
    /// It is also the check the numbers themselves want: they are transcribed from
    /// `qnamespace.h` rather than imported, so the one thing that can go wrong here is a digit.
    #[test]
    fn every_key_the_table_states_has_one_in_this_toolkit() {
        use viewer_host::Key as Stated;
        for key in Stated::ALL {
            let code = match key {
                Stated::A => 0x41,
                Stated::B => 0x42,
                Stated::C => 0x43,
                Stated::D => 0x44,
                Stated::E => 0x45,
                Stated::F => 0x46,
                Stated::G => 0x47,
                Stated::U => 0x55,
                Stated::V => 0x56,
                Stated::X => 0x58,
                Stated::One => 0x31,
                Stated::Two => 0x32,
                Stated::Nine => 0x39,
                Stated::Comma => 0x2c,
                Stated::F3 => 0x0100_0032,
                Stated::F4 => 0x0100_0033,
                Stated::F5 => 0x0100_0034,
                Stated::F7 => 0x0100_0036,
                Stated::F9 => 0x0100_0038,
                Stated::H => 0x48,
                Stated::J => 0x4a,
                Stated::K => 0x4b,
                Stated::L => 0x4c,
                Stated::M => 0x4d,
                Stated::N => 0x4e,
                Stated::O => 0x4f,
                Stated::P => 0x50,
                Stated::R => 0x52,
                Stated::S => 0x53,
                Stated::T => 0x54,
                Stated::W => 0x57,
                Stated::Y => 0x59,
                Stated::Z => 0x5a,
                Stated::Q => 0x51,
                Stated::Zero => 0x30,
                Stated::Plus => 0x2b,
                Stated::Minus => 0x2d,
                Stated::Equals => 0x3d,
                Stated::Slash => 0x2f,
                Stated::Question => 0x3f,
                Stated::Escape => 0x0100_0000,
                Stated::Delete => 0x0100_0007,
                Stated::Tab => 0x0100_0001,
                Stated::Space => 0x20,
                Stated::Enter => 0x0100_0004,
                Stated::Home => 0x0100_0010,
                Stated::End => 0x0100_0011,
                Stated::Left => 0x0100_0012,
                Stated::Right => 0x0100_0014,
                Stated::Up => 0x0100_0013,
                Stated::Down => 0x0100_0015,
                Stated::PageUp => 0x0100_0016,
                Stated::PageDown => 0x0100_0017,
            };
            assert_eq!(
                stated(code),
                Some(*key),
                "{key:?} is stated by the table and this host does not produce it"
            );
        }
    }

    /// A key the table states reads back as the number it was translated from.
    #[test]
    fn a_stated_key_reads_back_as_its_qt_number() {
        for key in viewer_host::Key::ALL {
            assert_eq!(stated(code(*key)), Some(*key), "{key:?}");
        }
    }

    /// **The Cyrillic `Щ` is the panel's key** where a United States board writes `O`: Qt reports
    /// `Qt::Key_Cyrillic_SHCHA` (`0x0429`) for it on a Russian layout, which [`stated`] states
    /// nothing for, and the key's place answers (review 2392-Q10). A Latin letter Qt reported is
    /// never moved by its place, and a place Qt gave no number for answers nothing.
    #[test]
    fn a_cyrillic_letter_is_the_latin_letter_at_its_place() {
        assert_eq!(stated(0x0429), None);
        assert_eq!(at_place(0x0429, 1, 32), Some(viewer_host::Key::O));
        assert_eq!(at_place(0x0429, 2, 0x4f), Some(viewer_host::Key::O));
        // Greek `Ο`, at the same place.
        assert_eq!(at_place(0x039f, 1, 32), Some(viewer_host::Key::O));
        assert_eq!(
            at_place(0x4f, 1, 33),
            None,
            "a Latin O is its layout's own key"
        );
        assert_eq!(at_place(0x0429, 0, 32), None);
    }

    /// Qt reports Shift and Tab as a key of its own, and §12.5.1's direction has to survive it.
    #[test]
    fn backtab_is_the_tab_key_with_shift_already_in_it() {
        assert_eq!(stated(0x0100_0002), Some(viewer_host::Key::Tab));
        assert!(shifted_by_name(0x0100_0002));
        assert!(!shifted_by_name(0x0100_0001));
    }

    /// A key this host does not bind produces nothing rather than a default one.
    #[test]
    fn an_unbound_key_is_nothing_rather_than_something() {
        // `Qt::Key_Semicolon`.
        assert_eq!(stated(0x3B), None);
    }
}
