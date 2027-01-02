//! What a `winit` window's keyboard and wheel come to before the shared table reads them.
//!
//! **One translation for both `winit` windows**, `quorra` and `quorra-confined` (review 2394, U08):
//! which `winit` key is which [`viewer_host::Key`], which modifiers cross, and what one wheel event
//! travelled. What a press *means* once translated is [`viewer_host::keys::meaning`]'s, and what a
//! wheel's travel comes to is [`viewer_host::WheelTravel`]'s and [`viewer_host::ZoomTravel`]'s
//! (ADRs 0526, 2274). A second copy of either is a second key table, which is the finding.

use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{Key, NamedKey};

/// Whether `event` is a key somebody pressed before this window had the keyboard, which no `winit`
/// window acts on (ADR 11573).
#[must_use]
pub fn pressed_elsewhere(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::KeyboardInput { event, is_synthetic, .. }
            if made_up_press(event.state, *is_synthetic)
    )
}

/// A press winit made up: on X11 and Windows it reports every key that is down as the window gets
/// the keyboard. The press was made at another window, or its own event is still to come and would
/// then count twice. What it makes up for a loss of the keyboard is a release, which does end
/// something here: what a key does while it is held.
const fn made_up_press(state: ElementState, is_synthetic: bool) -> bool {
    is_synthetic && matches!(state, ElementState::Pressed)
}

/// winit's modifier state as the three modifiers [`viewer_host::keys`] reads.
///
/// **A function rather than two lines in the event arm**, so that the one thing a `winit` window decides
/// about a modifier can be tested without a window: a `ModifiersState` is a set of bits and
/// nothing here calls winit. The toolkit hosts have the same seam.
///
/// **The table's `ctrl` is the platform's command modifier, named by its role** (ADRs 2048, 2072):
/// Control on Linux and Windows, ⌘ on macOS, where Control + wheel is the system's own screen
/// zoom and ⌘ is the key every program's save, copy and zoom are on. The other of the two and the
/// rest are deliberately folded into nothing: they belong to a window manager, and a host that
/// passed one of them as the command modifier would bind a key it was not given (ADRs 1192, 2856).
#[must_use]
pub fn held(state: winit::keyboard::ModifiersState) -> viewer_host::Modifiers {
    viewer_host::Modifiers {
        shift: state.shift_key(),
        ctrl: state.contains(COMMAND),
        alt: state.alt_key(),
    }
}

/// The modifier this platform's programs put their commands on: ⌘ on macOS, Control elsewhere.
pub const COMMAND: winit::keyboard::ModifiersState = if cfg!(target_os = "macos") {
    winit::keyboard::ModifiersState::SUPER
} else {
    winit::keyboard::ModifiersState::CONTROL
};

/// winit's key as the one [`viewer_host::keys`] states a meaning for, or nothing.
///
/// **This is the whole of what a `winit` window contributes to its key bindings**, which is the point of
/// ADR 0526: `winit::keyboard::Key` against `gdk::Key` against `Qt::Key` is what a toolkit is, and
/// what a press *means* is not. A letter arrives folded to lower case because none of the letters
/// the table binds means a second thing when shifted, and winit reports the shifted character.
#[must_use]
pub fn stated(key: &Key<&str>) -> Option<viewer_host::Key> {
    use viewer_host::Key as Stated;
    Some(match *key {
        Key::Named(NamedKey::Escape) => Stated::Escape,
        Key::Named(NamedKey::Delete) => Stated::Delete,
        Key::Named(NamedKey::F3) => Stated::F3,
        Key::Named(NamedKey::F4) => Stated::F4,
        Key::Named(NamedKey::F5) => Stated::F5,
        Key::Named(NamedKey::F7) => Stated::F7,
        Key::Named(NamedKey::F9) => Stated::F9,
        Key::Named(NamedKey::Tab) => Stated::Tab,
        Key::Named(NamedKey::Space) => Stated::Space,
        Key::Named(NamedKey::Enter) => Stated::Enter,
        Key::Named(NamedKey::Home) => Stated::Home,
        Key::Named(NamedKey::End) => Stated::End,
        Key::Named(NamedKey::ArrowLeft) => Stated::Left,
        Key::Named(NamedKey::ArrowRight) => Stated::Right,
        Key::Named(NamedKey::ArrowUp) => Stated::Up,
        Key::Named(NamedKey::ArrowDown) => Stated::Down,
        Key::Named(NamedKey::PageUp) => Stated::PageUp,
        Key::Named(NamedKey::PageDown) => Stated::PageDown,
        Key::Character(text) => return character(text),
        _ => return None,
    })
}

/// The character keys, from whatever a layout produced.
///
/// Separate from [`stated`] because winit reports these as text rather than as names, so the match
/// is on a string and the fold to lower case has to happen somewhere.
fn character(text: &str) -> Option<viewer_host::Key> {
    use viewer_host::Key as Stated;
    let mut characters = text.chars();
    let (first, rest) = (characters.next()?, characters.next());
    if rest.is_some() {
        // A dead key's composition or an input method's phrase. Nothing this table binds is more
        // than one character, and a page turn on the first letter of somebody's word would be a
        // key press this program invented.
        return None;
    }
    Some(match first.to_ascii_lowercase() {
        'a' => Stated::A,
        'b' => Stated::B,
        'c' => Stated::C,
        'd' => Stated::D,
        'e' => Stated::E,
        'f' => Stated::F,
        'g' => Stated::G,
        'u' => Stated::U,
        'v' => Stated::V,
        'x' => Stated::X,
        '1' => Stated::One,
        '2' => Stated::Two,
        '9' => Stated::Nine,
        ',' => Stated::Comma,
        'h' => Stated::H,
        'j' => Stated::J,
        'k' => Stated::K,
        'l' => Stated::L,
        'm' => Stated::M,
        'n' => Stated::N,
        'o' => Stated::O,
        'p' => Stated::P,
        'q' => Stated::Q,
        'r' => Stated::R,
        's' => Stated::S,
        't' => Stated::T,
        'w' => Stated::W,
        'y' => Stated::Y,
        'z' => Stated::Z,
        '0' => Stated::Zero,
        '+' => Stated::Plus,
        '-' => Stated::Minus,
        '=' => Stated::Equals,
        '/' => Stated::Slash,
        '?' => Stated::Question,
        _ => return None,
    })
}

/// The system whose own chords a window that draws its own controls answers and names: no
/// toolkit's, so the ones most programs share.
pub const SYSTEM: viewer_host::System = viewer_host::System::Plain;

/// What one `winit` wheel event travelled, as the shared row counts it: turned away from the
/// person positive, a wheel in notches and a touchpad in logical pixels (ADR 2274).
///
/// `winit` reports a wheel in lines, which are its notches, and a touchpad in physical pixels,
/// which the window's `scale` turns into the logical pixels [`viewer_host::WheelTravel`] counts —
/// so a notch moves the page as far as it does in the GTK and Qt windows, and a finger's travel is
/// the same distance at every scale.
#[must_use]
pub fn wheel_travel(delta: winit::event::MouseScrollDelta, scale: f32) -> viewer_host::WheelTravel {
    match delta {
        winit::event::MouseScrollDelta::LineDelta(x, y) => {
            viewer_host::WheelTravel::Notches { x, y }
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a scroll delta in pixels, which is tens"
        )]
        winit::event::MouseScrollDelta::PixelDelta(position) => viewer_host::WheelTravel::Pixels {
            x: position.x as f32 / scale,
            y: position.y as f32 / scale,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{held, made_up_press, stated, wheel_travel};
    use viewer_host::ZoomTravel;
    use winit::dpi::PhysicalPosition;
    use winit::event::{ElementState, MouseScrollDelta};
    use winit::keyboard::{Key, NamedKey};

    /// A key that was down as the window got the keyboard is no press of this window's, and a key's
    /// own press and both releases still arrive.
    #[test]
    fn only_a_press_made_up_for_a_key_already_down_is_left_out() {
        assert!(made_up_press(ElementState::Pressed, true));
        assert!(!made_up_press(ElementState::Pressed, false));
        assert!(!made_up_press(ElementState::Released, true));
        assert!(!made_up_press(ElementState::Released, false));
    }

    /// Every key the shared table states has a `winit` key in the two `winit` windows.
    ///
    /// **This is the instrument the level-hosts decision never had** (ADR 0526). The match below
    /// is exhaustive over [`viewer_host::Key`], so a binding added to `viewer-host` fails to
    /// compile here until this host says which key produces it; and the assertion then checks that
    /// the *runtime* translation agrees, so a key named here and forgotten in [`stated`] fails
    /// rather than drifting. `viewer-gtk` and `viewer-qt` carry the same test against their own
    /// toolkits.
    #[test]
    fn every_key_the_table_states_has_one_in_this_toolkit() {
        use viewer_host::Key as Stated;
        for named in Stated::ALL {
            let key: Key<&str> = match named {
                Stated::A => Key::Character("a"),
                Stated::B => Key::Character("b"),
                Stated::C => Key::Character("c"),
                Stated::D => Key::Character("d"),
                Stated::E => Key::Character("e"),
                Stated::F => Key::Character("f"),
                Stated::G => Key::Character("g"),
                Stated::U => Key::Character("u"),
                Stated::V => Key::Character("v"),
                Stated::X => Key::Character("x"),
                Stated::One => Key::Character("1"),
                Stated::Two => Key::Character("2"),
                Stated::Nine => Key::Character("9"),
                Stated::Comma => Key::Character(","),
                Stated::F3 => Key::Named(NamedKey::F3),
                Stated::F4 => Key::Named(NamedKey::F4),
                Stated::F5 => Key::Named(NamedKey::F5),
                Stated::F7 => Key::Named(NamedKey::F7),
                Stated::F9 => Key::Named(NamedKey::F9),
                Stated::H => Key::Character("h"),
                Stated::J => Key::Character("j"),
                Stated::K => Key::Character("k"),
                Stated::L => Key::Character("l"),
                Stated::M => Key::Character("m"),
                Stated::N => Key::Character("n"),
                Stated::O => Key::Character("o"),
                Stated::P => Key::Character("p"),
                Stated::Q => Key::Character("q"),
                Stated::R => Key::Character("r"),
                Stated::S => Key::Character("s"),
                Stated::T => Key::Character("t"),
                Stated::W => Key::Character("w"),
                Stated::Y => Key::Character("y"),
                Stated::Z => Key::Character("z"),
                Stated::Zero => Key::Character("0"),
                Stated::Plus => Key::Character("+"),
                Stated::Minus => Key::Character("-"),
                Stated::Equals => Key::Character("="),
                Stated::Slash => Key::Character("/"),
                Stated::Question => Key::Character("?"),
                Stated::Escape => Key::Named(NamedKey::Escape),
                Stated::Delete => Key::Named(NamedKey::Delete),
                Stated::Tab => Key::Named(NamedKey::Tab),
                Stated::Space => Key::Named(NamedKey::Space),
                Stated::Enter => Key::Named(NamedKey::Enter),
                Stated::Home => Key::Named(NamedKey::Home),
                Stated::End => Key::Named(NamedKey::End),
                Stated::Left => Key::Named(NamedKey::ArrowLeft),
                Stated::Right => Key::Named(NamedKey::ArrowRight),
                Stated::Up => Key::Named(NamedKey::ArrowUp),
                Stated::Down => Key::Named(NamedKey::ArrowDown),
                Stated::PageUp => Key::Named(NamedKey::PageUp),
                Stated::PageDown => Key::Named(NamedKey::PageDown),
            };
            assert_eq!(
                stated(&key),
                Some(*named),
                "{named:?} is stated by the table and this host does not produce it"
            );
        }
    }

    /// A `winit` window's whole contribution to what a modifier means, checked without a window.
    ///
    /// Shift, Alt and the platform's command modifier cross, each as itself (ADR 2856), and a
    /// modifier this program does not bind is folded into none of them (ADR 1192).
    #[test]
    fn the_modifiers_the_table_reads_cross_and_no_others_do() {
        use winit::keyboard::ModifiersState as Held;
        // Whichever of Control and ⌘ is not this platform's command modifier.
        let other = if cfg!(target_os = "macos") {
            Held::CONTROL
        } else {
            Held::SUPER
        };
        assert_eq!(held(Held::empty()), viewer_host::Modifiers::NONE);
        assert_eq!(held(Held::SHIFT), viewer_host::Modifiers::SHIFT);
        assert_eq!(held(super::COMMAND), viewer_host::Modifiers::CTRL);
        assert_eq!(
            held(Held::SHIFT | super::COMMAND),
            viewer_host::Modifiers::CTRL_SHIFT
        );
        assert_eq!(held(Held::ALT), viewer_host::Modifiers::ALT);
        assert_eq!(
            held(other),
            viewer_host::Modifiers::NONE,
            "a modifier this program does not bind is not passed off as one it does"
        );
    }

    /// A shifted letter is the same key, because none of them means a second thing shifted.
    #[test]
    fn a_capital_letter_is_the_same_key_as_its_lower_case() {
        assert_eq!(
            stated(&Key::Character("A")),
            stated(&Key::Character("a")),
            "winit reports the shifted character and the table binds the letter"
        );
    }

    /// An input method's phrase is not a key press this program invents a meaning for.
    #[test]
    fn a_composed_phrase_turns_no_page() {
        assert_eq!(stated(&Key::Character("ss")), None);
        assert_eq!(stated(&Key::Character("")), None);
    }

    /// One notch scrolls the shared distance, at every scale: `viewer_host::SCROLL_NOTCH` logical
    /// pixels, the row the GTK and Qt windows spend (ADR 2274).
    #[test]
    fn a_wheel_notch_scrolls_the_shared_distance() {
        for scale in [1.0, 2.0] {
            let travel = wheel_travel(MouseScrollDelta::LineDelta(0.0, -1.0), scale);
            assert_eq!(travel.distance(), (0.0, -viewer_host::SCROLL_NOTCH));
        }
    }

    /// A touchpad's physical pixels are logical ones before they are spent: ninety-six device
    /// pixels at scale 2 are forty-eight logical ones, one notch's worth.
    #[test]
    fn a_touchpads_pixels_are_counted_at_the_windows_scale() {
        let travel = wheel_travel(
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 96.0)),
            2.0,
        );
        assert_eq!(travel.distance(), (0.0, 48.0));
        assert_eq!(
            ZoomTravel::of(wheel_travel(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                    0.0,
                    f64::from(viewer_host::ZOOM_PIXELS)
                )),
                1.0
            )),
            ZoomTravel::Factor(viewer_core::ZOOM_STEP)
        );
    }

    /// An eighth of a notch under Control zooms by an eighth of a step at once, rather than being
    /// held back and spent as a whole click on the eighth eighth.
    #[test]
    fn an_eighth_of_a_notch_under_control_zooms_by_an_eighth_of_a_step() {
        assert_eq!(
            ZoomTravel::of(wheel_travel(MouseScrollDelta::LineDelta(0.0, 0.125), 1.0)),
            ZoomTravel::Factor(viewer_core::ZOOM_STEP.powf(0.125))
        );
        assert_eq!(
            ZoomTravel::of(wheel_travel(MouseScrollDelta::LineDelta(0.0, -3.0), 1.0)),
            ZoomTravel::Steps(-3)
        );
    }
}
