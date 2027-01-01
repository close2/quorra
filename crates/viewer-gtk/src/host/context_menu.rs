//! The menu of a right click, a long press or the menu key, as a `GtkPopoverMenu` (ADRs 10755, 11212).
//!
//! What it offers and what a line comes to are [`viewer_host::context_menu`]'s; here are GTK's gestures,
//! the popover and where it points. The small pictures at marked words are a row of buttons in it, which
//! is what GNOME's own programs put at the head of such a menu.
//!
//! **Nothing of it exists until somebody asks**: the gestures are there, and the menu, its actions and
//! its pictures are made each time it opens and dropped when it closes.
//!
//! A field that is typed into keeps GTK's own menu, with *Cut*, *Copy* and *Paste*, and has this one's
//! lines beneath them.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use gtk4::gdk::InputSource;
use gtk4::prelude::*;
use gtk4::{gio, glib};
use viewer_host::context_menu::{Asked, CarriedOut, Opened, Thing, open, waits, words};
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::native_window::NativeWindow;
use viewer_host::picture::PictureSize;

use super::commands::accelerator;
use super::input::SYSTEM;
use super::tools::picture;
use super::{Host, with};

/// The group the lines' actions live in, inserted on the popover.
const ACTIONS: &str = "under";

/// What the row of pictures is called inside the menu's model.
const PICTURES: &str = "pictures";

/// How far a finger may stray, in logical pixels, and still be pressing rather than dragging.
const STRAY: f64 = 12.0;

/// Whether this window has `entry`. *Find a Command…* has a button and a menu of its own here.
pub(super) fn has(entry: &Entry) -> bool {
    entry.acts(SYSTEM) != Some(viewer_host::WindowAct::FindCommand)
}

/// A menu that was asked for before the worker had said what it is made out of.
pub(super) struct Awaited {
    asked: Asked,
    parent: gtk4::Widget,
    place: gtk4::gdk::Rectangle,
    since: Instant,
}

/// Where the popover points, in logical pixels of the widget it stands over.
fn rectangle(x: f64, y: f64, wide: f64, tall: f64) -> gtk4::gdk::Rectangle {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a place inside a window, in whole logical pixels"
    )]
    let whole = |length: f64| length.round() as i32;
    gtk4::gdk::Rectangle::new(whole(x), whole(y), whole(wide).max(1), whole(tall).max(1))
}

impl Host {
    /// Opens the menu of what is under the point, in logical pixels of the page area.
    pub(super) fn menu_at(&mut self, x: f64, y: f64) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position inside a window is far inside f32's exact integer range"
        )]
        let at = ((x * self.scale) as f32, (y * self.scale) as f32);
        let page = self.ui.page_area.clone();
        self.open_the_menu(Asked::At(at), &page, rectangle(x, y, 1.0, 1.0));
    }

    /// The menu key, or Shift with F10: the menu of what the keyboard is on. Whether the key was that,
    /// and is spent.
    ///
    /// Asked ahead of the widget that has the keyboard, since `GtkWindow` takes both keys for its menu
    /// bar before it. **A field that is typed into has the key all the same** and answers with its own
    /// menu, and so has whatever is neither the page nor a tab.
    pub(super) fn menu_key(&mut self, key: gtk4::gdk::Key, held: gtk4::gdk::ModifierType) -> bool {
        if !asks_for_one(key, held) {
            return false;
        }
        if let Some(focus) = GtkWindowExt::focus(&self.ui.window) {
            if focus.is::<gtk4::Text>() || focus.is::<gtk4::TextView>() {
                if focus.is_ancestor(&self.ui.page_area) {
                    beneath_the_field_s_own(self, &focus);
                }
                return false;
            }
            let ours = focus == self.ui.page_area
                || focus.is_ancestor(&self.ui.page_area)
                || focus == self.ui.documents;
            if !ours || focus.ancestor(gtk4::Popover::static_type()).is_some() {
                return false;
            }
        }
        let documents = self.ui.documents.clone();
        if GtkWindowExt::focus(&self.ui.window).as_ref() == Some(documents.upcast_ref()) {
            let front = self.state.documents.focused_index();
            if let Some(place) =
                tab_label(&documents, front).and_then(|tab| within(&tab, &documents))
            {
                self.open_the_menu(Asked::AtTab(front), &documents, place);
                return true;
            }
        }
        let page = self.ui.page_area.clone();
        let middle = rectangle(
            f64::from(page.width()) / 2.0,
            f64::from(page.height()) / 3.0,
            1.0,
            1.0,
        );
        self.open_the_menu(Asked::WithTheKeyboard, &page, middle);
        true
    }

    /// Opens the menu over `parent`, pointing at `place`, or beside the thing the keyboard is on.
    fn open_the_menu(
        &mut self,
        asked: Asked,
        parent: &impl IsA<gtk4::Widget>,
        place: gtk4::gdk::Rectangle,
    ) {
        if let Some(held) = self.holding() {
            self.say(held);
            return;
        }
        if waits(&self.state, asked, &has) {
            self.menu_awaits = Some(Awaited {
                asked,
                parent: parent.clone().upcast(),
                place,
                since: Instant::now(),
            });
            #[cfg(test)]
            self.pump(std::collections::VecDeque::new());
            return;
        }
        self.menu_awaits = None;
        let Some(opened) = open(&self.state, asked, &has) else {
            return;
        };
        let place = opened.beside.map_or(place, |quad| {
            let (x, y, wide, tall) = viewer_host::bounds(quad);
            let logical = |length: f32| f64::from(length) / self.scale;
            // A thing half out of sight has its menu where it can be seen.
            let page = &self.ui.page_area;
            let x = logical(x).clamp(0.0, f64::from(page.width()));
            let y = logical(y).clamp(0.0, f64::from(page.height()));
            rectangle(x, y, logical(wide), logical(tall))
        });
        let menu = menu(&Rc::new(opened), &self.me);
        menu.set_parent(parent);
        menu.set_pointing_to(Some(&place));
        // GTK puts it on the other side by itself where there is no room below.
        menu.set_position(gtk4::PositionType::Bottom);
        menu.set_has_arrow(false);
        menu.set_halign(gtk4::Align::Start);
        // From an idle: GTK is inside the closing when it says so, and the chosen action comes after.
        menu.connect_closed(|menu| {
            let menu = menu.clone();
            glib::idle_add_local_once(move || menu.unparent());
        });
        menu.popup();
    }

    /// Opens the menu that waits for its answers where they are there, and says that it does not open where
    /// the person has waited for longer than they still mean it.
    pub(super) fn open_the_menu_awaited(&mut self) {
        let Some(awaited) = self.menu_awaits.take() else {
            return;
        };
        if !waits(&self.state, awaited.asked, &has) {
            self.open_the_menu(awaited.asked, &awaited.parent, awaited.place);
        } else if awaited.since.elapsed() > viewer_host::in_order::KEPT_FOR {
            self.say(viewer_host::answering::NOT_ANSWERED_YET);
        } else {
            self.menu_awaits = Some(awaited);
        }
    }

    /// The line `entry` of the menu `opened` was chosen.
    fn choose_under(&mut self, opened: &Opened, entry: usize) {
        if let Some(held) = self.holding() {
            self.say(held);
            return;
        }
        let Some(carried) = opened.chosen(&self.state, entry) else {
            return;
        };
        match carried {
            CarriedOut::AsFromAMenu(_) => self.choose_command(entry),
            CarriedOut::Send(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
                self.refresh_chrome();
            }
            CarriedOut::Hold(annotation) => {
                let said = self.state.showing.annotating.hold(annotation);
                self.say(said);
                self.refresh_chrome();
            }
            CarriedOut::Find(words) => {
                self.ui.find_entry.set_text(&words);
                self.show_the_find_bar();
                self.retype(words);
            }
            CarriedOut::InTheBoxOf(comment, act) => {
                viewer_host::noting::for_a_note(self, comment, act);
                self.mind_the_popups();
                self.refresh_chrome();
            }
            CarriedOut::Close(tab) => self.close_the_tab(tab),
            CarriedOut::ShowSigned(place) => self.show_as_signed(place),
        }
    }

    /// Closes the document of the tab at `index`; where it was behind, the one in front comes back.
    fn close_the_tab(&mut self, index: usize) {
        let front = self.state.documents.focused();
        let Some(closing) = self.state.documents.id_at(index) else {
            return;
        };
        self.go_to_document(closing);
        self.close_document();
        // Not while the question about its unsaved work is up, which is about the document in sight.
        let documents = &self.state.documents;
        if documents.index_of(closing).is_none() && documents.index_of(front).is_some() {
            self.go_to_document(front);
        }
    }
}

/// The popover of `opened`.
fn menu(opened: &Rc<Opened>, me: &Weak<RefCell<Host>>) -> gtk4::PopoverMenu {
    let offer = &opened.offer;
    let model = gio::Menu::new();
    let actions = gio::SimpleActionGroup::new();
    let pictures = offer.pictures();
    if !pictures.is_empty() {
        let section = gio::Menu::new();
        let row = gio::MenuItem::new(None, None);
        row.set_attribute_value("custom", Some(&PICTURES.to_variant()));
        section.append_item(&row);
        model.append_section(None, &section);
    }
    for group in offer.beneath() {
        let section = gio::Menu::new();
        for &index in group {
            let entry = &ENTRIES[index];
            let line = gio::MenuItem::new(Some(&words(entry)), Some(&action(index)));
            if let Some(accel) = accelerator(entry) {
                line.set_attribute_value("accel", Some(&accel.to_variant()));
            }
            section.append_item(&line);
        }
        model.append_section(None, &section);
    }
    for index in offer.groups.concat() {
        let act = gio::SimpleAction::new(&format!("line-{index}"), None);
        let (listener, opened) = (me.clone(), Rc::clone(opened));
        act.connect_activate(move |_, _| {
            // Once the menu is gone and the keyboard is back where it was.
            let (listener, opened) = (listener.clone(), Rc::clone(&opened));
            glib::idle_add_local_once(move || {
                with(&listener, |host| host.choose_under(&opened, index));
            });
        });
        actions.add_action(&act);
    }
    let menu = gtk4::PopoverMenu::from_model(Some(&model));
    menu.insert_action_group(ACTIONS, Some(&actions));
    menu.update_property(&[gtk4::accessible::Property::Label(offer.thing.name())]);
    if !pictures.is_empty() {
        menu.add_child(&row_of_pictures(&pictures, &menu), PICTURES);
    }
    menu
}

/// The action of the line at `index`.
fn action(index: usize) -> String {
    format!("{ACTIONS}.line-{index}")
}

/// The commands at `lines` as small pictures side by side, each with its name in its tip and for a
/// screen reader.
fn row_of_pictures(lines: &[usize], menu: &gtk4::PopoverMenu) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
    row.set_homogeneous(true);
    for &index in lines {
        let entry = &ENTRIES[index];
        let button = gtk4::Button::new();
        match picture(entry.label, PictureSize::Row) {
            Some(picture) => button.set_child(Some(&picture)),
            None => button.set_label(entry.label),
        }
        button.add_css_class("flat");
        button.set_tooltip_text(Some(entry.label));
        button.update_property(&[gtk4::accessible::Property::Label(entry.label)]);
        button.set_action_name(Some(&action(index)));
        let menu = menu.downgrade();
        button.connect_clicked(move |_| {
            if let Some(menu) = menu.upgrade() {
                menu.popdown();
            }
        });
        row.append(&button);
    }
    row
}

/// The label of the tab at `index`.
fn tab_label(documents: &gtk4::Notebook, index: usize) -> Option<gtk4::Widget> {
    let page = documents.nth_page(Some(u32::try_from(index).ok()?))?;
    documents.tab_label(&page)
}

/// Where the tab around `label` is in `documents`: the label's own room and what is around it.
fn within(label: &gtk4::Widget, documents: &gtk4::Notebook) -> Option<gtk4::gdk::Rectangle> {
    let tab = label.parent()?;
    let bounds = tab.compute_bounds(documents)?;
    Some(rectangle(
        f64::from(bounds.x()),
        f64::from(bounds.y()),
        f64::from(bounds.width()),
        f64::from(bounds.height()),
    ))
}

/// Whether the event a gesture is at was made by a finger or a pen, which have no second button.
pub(super) fn by_touch(gesture: &impl IsA<gtk4::EventController>) -> bool {
    let source = gesture.current_event_device().map(|device| device.source());
    matches!(source, Some(InputSource::Touchscreen | InputSource::Pen))
}

/// What the page's own drag gesture is about, from its press to its release.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Rest {
    /// A press the page has been told of.
    #[default]
    Told,
    /// A finger or a pen down at this point, which has neither moved nor stayed long enough to say
    /// what it is doing.
    Waits(f64, f64),
    /// A press that became a menu, and is none of the page's.
    Spent,
}

/// Keeps a finger's or a pen's press from the page until it is one: a press takes the marking away,
/// and a long press on marked words asks what can be done with them.
#[derive(Debug, Default)]
pub(super) struct Resting(Cell<Rest>);

/// What the page is told when its drag gesture goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Tells {
    /// Nothing.
    Nothing,
    /// The press that waited, and then this.
    PressedFirst(f64, f64),
    /// This.
    This,
}

impl Resting {
    /// The press at `(x, y)` begins; whether the page is told of it now.
    pub(super) fn begins(&self, by_touch: bool, (x, y): (f64, f64)) -> bool {
        self.0.set(if by_touch {
            Rest::Waits(x, y)
        } else {
            Rest::Told
        });
        !by_touch
    }

    /// The pointer has gone `(dx, dy)` from the press, or has been lifted there.
    pub(super) fn goes_on(&self, dx: f64, dy: f64, lifted: bool) -> Tells {
        match self.0.get() {
            Rest::Told => Tells::This,
            Rest::Spent => Tells::Nothing,
            Rest::Waits(..) if !lifted && dx.hypot(dy) < STRAY => Tells::Nothing,
            Rest::Waits(x, y) => {
                self.0.set(Rest::Told);
                Tells::PressedFirst(x, y)
            }
        }
    }

    /// The press has lasted; whether it becomes a menu.
    pub(super) fn lasts(&self) -> bool {
        let waits = matches!(self.0.get(), Rest::Waits(..));
        if waits {
            self.0.set(Rest::Spent);
        }
        waits
    }
}

/// The gestures that ask for a menu on the page and on the tabs of the documents.
pub(super) fn listen(
    overlay: &gtk4::Overlay,
    documents: &gtk4::Notebook,
    me: &Weak<RefCell<Host>>,
    resting: &Rc<Resting>,
) {
    let click = gtk4::GestureClick::new();
    click.set_button(gtk4::gdk::BUTTON_SECONDARY);
    let listener = me.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        gesture.set_state(gtk4::EventSequenceState::Claimed);
        with(&listener, |host| host.menu_at(x, y));
    });
    overlay.add_controller(click);

    let long = gtk4::GestureLongPress::new();
    let (listener, waiting) = (me.clone(), Rc::clone(resting));
    long.connect_pressed(move |gesture, x, y| {
        // A finger on one of the fields' own controls is the control's.
        if waiting.lasts() {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            with(&listener, |host| host.menu_at(x, y));
        }
    });
    overlay.add_controller(long);

    // In the capture phase, before the strip takes the press as one on its tab.
    let click = gtk4::GestureClick::new();
    click.set_button(gtk4::gdk::BUTTON_SECONDARY);
    click.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        if ask_at_a_tab(&listener, gesture.widget(), (x, y)) {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    });
    documents.add_controller(click);
    let long = gtk4::GestureLongPress::new();
    long.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    long.connect_pressed(move |gesture, x, y| {
        if by_touch(gesture) && ask_at_a_tab(&listener, gesture.widget(), (x, y)) {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        }
    });
    documents.add_controller(long);
}

/// Opens the menu of the tab at `(x, y)` in the strip of documents; whether there is one.
fn ask_at_a_tab(me: &Weak<RefCell<Host>>, strip: Option<gtk4::Widget>, (x, y): (f64, f64)) -> bool {
    let Some(documents) = strip.and_downcast::<gtk4::Notebook>() else {
        return false;
    };
    if !documents.shows_tabs() {
        return false;
    }
    let pages = documents.n_pages();
    let at = (0..pages).map(|page| page as usize).find_map(|index| {
        let place = within(&tab_label(&documents, index)?, &documents)?;
        let inside = |from: i32, length: i32, at: f64| {
            (f64::from(from)..f64::from(from) + f64::from(length)).contains(&at)
        };
        (inside(place.x(), place.width(), x) && inside(place.y(), place.height(), y))
            .then_some((index, place))
    });
    let Some((index, place)) = at else {
        return false;
    };
    with(me, |host| {
        host.open_the_menu(Asked::AtTab(index), &documents, place);
    });
    true
}

/// Puts this menu's lines beneath GTK's own in the field `widget` is or is inside of, when a person is
/// about to open that: not before, since most fields are never asked.
pub(super) fn beneath_the_field_s_own(host: &Host, widget: &gtk4::Widget) {
    let lines = || {
        let offer = viewer_host::context_menu::offer(&host.state.viewer, Thing::Field, &has);
        let menu = gio::Menu::new();
        for index in offer.groups.concat() {
            menu.append_item(&super::commands::item(index, &ENTRIES[index]));
        }
        menu
    };
    let mut at = Some(widget.clone());
    while let Some(widget) = at {
        if let Some(entry) = widget.downcast_ref::<gtk4::Entry>() {
            if entry.extra_menu().is_none() {
                entry.set_extra_menu(Some(&lines()));
            }
            return;
        }
        if let Some(entry) = widget.downcast_ref::<gtk4::PasswordEntry>() {
            if entry.extra_menu().is_none() {
                entry.set_extra_menu(Some(&lines()));
            }
            return;
        }
        if let Some(view) = widget.downcast_ref::<gtk4::TextView>() {
            if view.extra_menu().is_none() {
                view.set_extra_menu(Some(&lines()));
            }
            return;
        }
        at = widget.parent();
    }
}

/// Whether `key` asks for a menu: the menu key, or Shift with F10.
fn asks_for_one(key: gtk4::gdk::Key, held: gtk4::gdk::ModifierType) -> bool {
    use gtk4::gdk::{Key, ModifierType};
    key == Key::Menu || (key == Key::F10 && held.contains(ModifierType::SHIFT_MASK))
}
