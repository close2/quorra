//! The host's checks that need no display.

use super::input::{at_place, key_pressed, keyval, modifiers};
use gtk4::gdk::Key as Gdk;
use viewer_host::Tab;

/// This host's whole contribution to what a modifier means, checked without a display.
///
/// Shift, Control and Alt cross, each as itself, and a modifier this program does not bind is folded
/// into none of them (ADR 1192).
#[test]
fn the_modifiers_the_table_reads_cross_and_no_others_do() {
    use gtk4::gdk::ModifierType as Held;
    assert_eq!(modifiers(Held::empty()), viewer_host::Modifiers::NONE);
    assert_eq!(modifiers(Held::SHIFT_MASK), viewer_host::Modifiers::SHIFT);
    assert_eq!(modifiers(Held::CONTROL_MASK), viewer_host::Modifiers::CTRL);
    assert_eq!(
        modifiers(Held::SHIFT_MASK | Held::CONTROL_MASK),
        viewer_host::Modifiers::CTRL_SHIFT
    );
    assert_eq!(modifiers(Held::ALT_MASK), viewer_host::Modifiers::ALT);
    assert_eq!(
        modifiers(Held::SUPER_MASK | Held::META_MASK),
        viewer_host::Modifiers::NONE,
        "a modifier this program does not bind is not passed off as one it does"
    );
}

/// Every key the shared table states has a `gdk::Key` in this host.
///
/// **This is the instrument the level-hosts decision never had** (ADR 0526). The match is
/// exhaustive over [`viewer_host::Key`], so a binding added to `viewer-host` fails to compile
/// here until this host says which key produces it, and the assertion then checks that the
/// *runtime* translation agrees — a key named here and forgotten in [`key_pressed`] fails
/// rather than drifting. `viewer-ui` and `viewer-qt` carry the same test against their own
/// toolkits.
///
/// It needs no display: a `gdk::Key` is a wrapped keyval and nothing here calls into GTK.
#[test]
fn every_key_the_table_states_has_one_in_this_toolkit() {
    use viewer_host::Key as Stated;
    for stated in Stated::ALL {
        let key = match stated {
            Stated::A => Gdk::a,
            Stated::B => Gdk::b,
            Stated::C => Gdk::c,
            Stated::D => Gdk::d,
            Stated::E => Gdk::e,
            Stated::F => Gdk::f,
            Stated::G => Gdk::g,
            Stated::U => Gdk::u,
            Stated::V => Gdk::v,
            Stated::X => Gdk::x,
            Stated::One => Gdk::_1,
            Stated::Two => Gdk::_2,
            Stated::Nine => Gdk::_9,
            Stated::Comma => Gdk::comma,
            Stated::F3 => Gdk::F3,
            Stated::F4 => Gdk::F4,
            Stated::F5 => Gdk::F5,
            Stated::F7 => Gdk::F7,
            Stated::F9 => Gdk::F9,
            Stated::H => Gdk::h,
            Stated::J => Gdk::j,
            Stated::K => Gdk::k,
            Stated::L => Gdk::l,
            Stated::M => Gdk::m,
            Stated::N => Gdk::n,
            Stated::O => Gdk::o,
            Stated::P => Gdk::p,
            Stated::R => Gdk::r,
            Stated::S => Gdk::s,
            Stated::T => Gdk::t,
            Stated::W => Gdk::w,
            Stated::Y => Gdk::y,
            Stated::Z => Gdk::z,
            Stated::Q => Gdk::q,
            Stated::Zero => Gdk::_0,
            Stated::Plus => Gdk::plus,
            Stated::Minus => Gdk::minus,
            Stated::Equals => Gdk::equal,
            Stated::Slash => Gdk::slash,
            Stated::Question => Gdk::question,
            Stated::Escape => Gdk::Escape,
            Stated::Delete => Gdk::Delete,
            Stated::Tab => Gdk::Tab,
            Stated::Space => Gdk::space,
            Stated::Enter => Gdk::Return,
            Stated::Home => Gdk::Home,
            Stated::End => Gdk::End,
            Stated::Left => Gdk::Left,
            Stated::Right => Gdk::Right,
            Stated::Up => Gdk::Up,
            Stated::Down => Gdk::Down,
            Stated::PageUp => Gdk::Page_Up,
            Stated::PageDown => Gdk::Page_Down,
        };
        assert_eq!(
            key_pressed(key),
            Some(*stated),
            "{stated:?} is stated by the table and this host does not produce it"
        );
    }
}

/// Every panel the shared list states has a page of this notebook, at the same place.
///
/// **The instrument `doc/todo/30`'s "all three hosts stay level" never had for a *panel***, and
/// the same shape as the key test above (ADR 0526). Two halves: [`super::panels::notebook_page`] is
/// exhaustive over [`viewer_host::Tab`], so a panel added there fails to compile in this host
/// — and in `Host::panel_of`, which is where its answer has to come from — and the assertion
/// then checks that this host's page numbers are the shared list's own order, which is what
/// `Ui::slots` is indexed by. `viewer-ui` and `viewer-qt` carry the same test.
///
/// It needs no display: nothing here calls into GTK.
#[test]
fn every_panel_the_list_states_has_a_page_of_this_notebook() {
    for (place, tab) in Tab::ALL.iter().enumerate() {
        assert_eq!(
            u64::from(super::panels::notebook_page(*tab)),
            place as u64,
            "{tab:?} is the {place}th panel and this host puts it somewhere else"
        );
    }
}

/// §12.3.3's title reaches this host's `GtkLabel` as the document stored it — logical order,
/// nominal letters — which is the text Pango's own bidirectional algorithm and shaping start
/// from (ADR 1417).
///
/// `quorra` joins and orders a label itself, in `viewer-ui`'s chrome and nowhere shared; a row
/// that reached this host already ordered would be reordered a second time by Pango. Driven under
/// `Xvfb`, Pango draws the same joined forms, in the same order, as `quorra`'s chrome does.
#[test]
fn an_arabic_outline_title_reaches_pango_as_stored() {
    let stored =
        "\u{627}\u{644}\u{641}\u{635}\u{644} 12: \u{627}\u{644}\u{633}\u{644}\u{627}\u{645}";
    let outline = pdf_model::outline::Outline {
        items: vec![pdf_model::outline::Item {
            id: pdf_syntax::ObjectId::new(5, 0),
            title: stored.to_owned(),
            title_languages: Vec::new(),
            destination: None,
            open: false,
            italic: false,
            bold: false,
            colour: [0.0; 3],
            children: Vec::new(),
        }],
        stated_count: None,
        language: None,
    };
    let rows = viewer_host::panel::outline_rows(&outline);
    assert_eq!(rows.first().map(|row| row.label.as_str()), Some(stored));
}

/// A capital letter is the same key, because GDK reports the shifted keyval.
#[test]
fn a_capital_letter_is_the_same_key_as_its_lower_case() {
    assert_eq!(key_pressed(Gdk::A), key_pressed(Gdk::a));
    assert_eq!(key_pressed(Gdk::Z), key_pressed(Gdk::z));
}

/// A keypad key is the key its main keyboard's twin is (ADR 8272), with Num Lock on and off, and
/// a keypad key whose twin is unbound stays unbound.
#[test]
fn a_keypad_key_is_its_main_keyboards_twin() {
    let twins = [
        (Gdk::KP_Add, Gdk::plus),
        (Gdk::KP_Subtract, Gdk::minus),
        (Gdk::KP_Equal, Gdk::equal),
        (Gdk::KP_Divide, Gdk::slash),
        (Gdk::KP_0, Gdk::_0),
        (Gdk::KP_Tab, Gdk::Tab),
        (Gdk::KP_Space, Gdk::space),
        (Gdk::KP_Enter, Gdk::Return),
        (Gdk::KP_Home, Gdk::Home),
        (Gdk::KP_End, Gdk::End),
        (Gdk::KP_Left, Gdk::Left),
        (Gdk::KP_Right, Gdk::Right),
        (Gdk::KP_Up, Gdk::Up),
        (Gdk::KP_Down, Gdk::Down),
        (Gdk::KP_Page_Up, Gdk::Page_Up),
        (Gdk::KP_Page_Down, Gdk::Page_Down),
    ];
    for (keypad, main) in twins {
        assert!(key_pressed(main).is_some(), "{main:?} is bound");
        assert_eq!(key_pressed(keypad), key_pressed(main), "{keypad:?}");
    }
    assert_eq!(key_pressed(Gdk::KP_Insert), key_pressed(Gdk::Insert));
    assert_eq!(key_pressed(Gdk::KP_Insert), None);
}

/// A key this host does not bind produces nothing rather than a default.
#[test]
fn an_unbound_key_is_nothing_rather_than_something() {
    assert_eq!(key_pressed(Gdk::F1), None);
    assert_eq!(key_pressed(Gdk::semicolon), None);
}

/// A right-to-left paragraph's stops reach Pango from the line's start edge with each side
/// renamed by that edge (ADR 1690): in a label 400 px wide, a stop 75 points (100 px) from the
/// left margin whose text ends at it is 300 px from the right and `Left` there, and one whose
/// text starts at it `Right`; a paragraph read left to right keeps both as they are.
#[test]
fn a_right_to_left_stop_reaches_pango_from_the_right_edge_by_its_name_there() {
    use viewer_host::popup::{TabSide, TabStop};
    let stop = |side, at| TabStop {
        side,
        at,
        leader: None,
    };
    let stops = [stop(TabSide::Right, 75.0), stop(TabSide::Left, 150.0)];
    let handed = |tabs: pango::TabArray| -> Vec<(pango::TabAlign, i32)> {
        (0..tabs.size()).map(|index| tabs.tab(index)).collect()
    };
    assert_eq!(
        handed(super::rich_text::pango_tabs(
            &viewer_host::popup::from_start_edge(&stops, 300.0),
            true
        )),
        vec![(pango::TabAlign::Right, 200), (pango::TabAlign::Left, 300)]
    );
    assert_eq!(
        handed(super::rich_text::pango_tabs(&stops, false)),
        vec![(pango::TabAlign::Right, 100), (pango::TabAlign::Left, 200)]
    );
}

/// **The Cyrillic `щ` is the panel's key** where a United States board writes `o`: GDK reports
/// `Cyrillic_shcha` for it on a Russian layout, which [`key_pressed`] states nothing for, and the
/// key's XKB keycode answers (review 2392-Q10, ADR 4139). A Latin keyval is never moved by its
/// place.
#[test]
fn a_cyrillic_letter_is_the_latin_letter_at_its_place() {
    assert_eq!(key_pressed(Gdk::Cyrillic_shcha), None);
    assert_eq!(at_place(Gdk::Cyrillic_shcha, 32), Some(viewer_host::Key::O));
    assert_eq!(at_place(Gdk::Greek_omicron, 32), Some(viewer_host::Key::O));
    assert_eq!(
        at_place(Gdk::p, 32),
        None,
        "a Latin p is its layout's own key"
    );
}

/// A key the table states reads back as the keyval a menu shows for it.
#[test]
fn a_stated_key_reads_back_as_its_keyval() {
    for key in viewer_host::Key::ALL {
        assert_eq!(key_pressed(keyval(*key)), Some(*key), "{key:?}");
    }
}
