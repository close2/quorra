//! The box of a note and the bar at the marked words, as GTK controls over the page (ADRs 11354,
//! 11355).
//!
//! What they say and what comes of a press is [`viewer_host::noting`]'s and
//! [`viewer_host::marked_bar`]'s; here are the widgets. The box is built again where what it says
//! changes, and only moved otherwise, so that a scroll does not take the keyboard from it.

use gtk4::prelude::*;
use gtk4::{glib, pango};
use viewer_host::marked_bar::{self, By};
use viewer_host::menu::ENTRIES;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::noting::{self, Button, MARGIN, Shown};
use viewer_host::picture::PictureSize;
use viewer_host::{c_text, trace::Topic};

use super::tools::picture;
use super::{Host, with};

/// How wide the box is, in logical pixels, where the window has the room.
const WIDE: f64 = 320.0;

/// The tallest its reading part grows before it scrolls, in logical pixels.
const TALLEST: i32 = 260;

/// The least it keeps in a window too low for the whole box, in logical pixels.
const LEAST: i32 = 40;

/// The room inside the box's edge, in logical pixels.
const ROUND: i32 = 10;

/// How tall the field is that a note is written in, in logical pixels.
const FIELD: i32 = 84;

/// The box on the page.
#[derive(Debug)]
pub(super) struct NoteBox {
    frame: gtk4::Box,
    /// Left, top, width and height, in logical pixels of the page's area.
    place: [f64; 4],
    /// What it was built from.
    built: Shown,
    /// The part that is read, where there is something to read.
    reading: Option<gtk4::ScrolledWindow>,
    /// The text field, where something is written.
    #[cfg(test)]
    field: Option<gtk4::Widget>,
}

/// The bar on the page.
#[derive(Debug)]
pub(super) struct Bar {
    row: gtk4::Box,
}

impl NoteBox {
    /// Whether the keyboard is in the box.
    pub(super) fn has_the_keyboard(&self, focused: Option<&gtk4::Widget>) -> bool {
        focused.is_some_and(|focused| focused.is_ancestor(&self.frame))
    }

    /// The part that is read made as tall as its words at `wide`, as far as [`TALLEST`] and the
    /// `free` height of the page let it: a scroller asks for one line of its own accord, and the
    /// page's layer gives a child no more than it asks for.
    fn fit_the_reading(&self, wide: i32, free: i32) {
        let Some(scroller) = &self.reading else {
            return;
        };
        let Some(said) = scroller.child() else {
            return;
        };
        scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scroller.set_min_content_height(1);
        let (rest, ..) = self.frame.measure(gtk4::Orientation::Vertical, wide);
        let most = free.saturating_sub(rest).clamp(LEAST, TALLEST);
        let inner = wide.saturating_sub(2 * ROUND + 2).max(1);
        let (_, tall, ..) = said.measure(gtk4::Orientation::Vertical, inner);
        // A scroller that may scroll keeps room for its bar's least length.
        scroller.set_policy(
            gtk4::PolicyType::Never,
            if tall > most {
                gtk4::PolicyType::Automatic
            } else {
                gtk4::PolicyType::Never
            },
        );
        scroller.set_min_content_height(tall.clamp(1, most));
    }

    /// The text field, for a test to type into.
    #[cfg(test)]
    pub(super) fn field(&self) -> Option<&gtk4::Widget> {
        self.field.as_ref()
    }
}

impl Host {
    /// The box and its place, as [`noting::shown`] has them now.
    pub(super) fn place_the_note_box(&mut self) {
        let Some(shown) = noting::shown(&self.state) else {
            self.take_the_note_box_away();
            return;
        };
        let stands = self
            .note_box
            .as_ref()
            .is_some_and(|there| there.built.stands_as(&shown));
        if !stands {
            self.build_the_note_box(&shown);
        }
        let Some(there) = self.note_box.as_ref() else {
            return;
        };
        let scale = self.scale;
        let over = f64::from(self.over_the_page()) / scale;
        let page = &self.ui.page_area;
        let room = (f64::from(page.width()), f64::from(page.height()));
        let wide = WIDE.min(room.0 - 2.0 * f64::from(MARGIN)).max(1.0);
        #[expect(clippy::cast_possible_truncation, reason = "at most the 320 above")]
        let wide = wide as i32;
        // The buttons' own words, in a theme with wide ones, may ask for more than that.
        let (least, ..) = there.frame.measure(gtk4::Orientation::Horizontal, -1);
        let wide = wide.max(least);
        there.frame.set_size_request(wide, -1);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a window's height, far inside i32"
        )]
        let free = (room.1 - over - 2.0 * f64::from(MARGIN)).max(0.0) as i32;
        there.fit_the_reading(wide, free);
        let (_, tall, ..) = there.frame.measure(gtk4::Orientation::Vertical, wide);
        let (left, top, about_wide, about_tall) = shown.about;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "places inside a window, far inside f32's exact integers"
        )]
        let (x, y) = {
            let logical = |length: f32| (f64::from(length) / scale) as f32;
            noting::beside(
                (
                    logical(left),
                    logical(top),
                    logical(about_wide),
                    logical(about_tall),
                ),
                (logical_length(wide), logical_length(tall)),
                (
                    0.0,
                    over as f32,
                    room.0 as f32,
                    (room.1 - over).max(0.0) as f32,
                ),
                MARGIN,
            )
        };
        self.ui
            .fixed
            .move_(&there.frame, f64::from(x), f64::from(y));
        if let Some(there) = &mut self.note_box {
            there.place = [f64::from(x), f64::from(y), f64::from(wide), f64::from(tall)];
        }
    }

    /// Where the box stands, in logical pixels of the page's area, while one is up.
    pub(super) fn note_box_place(&self) -> Option<[f64; 4]> {
        self.note_box.as_ref().map(|there| there.place)
    }

    /// How much of the page's top the window's own rows lie over, in device pixels.
    fn over_the_page(&self) -> u32 {
        self.message_row().saturating_add(self.bar_row())
    }

    /// The box taken off the page, and the keyboard back on it where the box had it.
    fn take_the_note_box_away(&mut self) {
        let Some(gone) = self.note_box.take() else {
            return;
        };
        let had_it = gone.has_the_keyboard(GtkWindowExt::focus(&self.ui.window).as_ref());
        self.ui.fixed.remove(&gone.frame);
        if had_it {
            self.ui.page_area.grab_focus();
        }
    }

    /// The box built from `shown`, in place of the one there is.
    fn build_the_note_box(&mut self, shown: &Shown) {
        if let Some(gone) = self.note_box.take() {
            self.ui.fixed.remove(&gone.frame);
        }
        self.state.trace.say(
            Topic::Events,
            format_args!("a note's box is up, stage {}", shown.stage),
        );
        let frame = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        for class in ["background", "frame", "quorra-note"] {
            frame.add_css_class(class);
        }
        frame.set_accessible_role(gtk4::AccessibleRole::Group);
        frame.update_property(&[gtk4::accessible::Property::Label(&shown.name)]);
        let inside = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        around(&inside, ROUND);
        frame.append(&inside);
        if !shown.who.is_empty() || !shown.when.is_empty() {
            inside.append(&head(&shown.who, &shown.when));
        }
        let reading = reading(shown);
        let field = shown.field.as_ref().map(|field| {
            let label = words(&field.label);
            label.add_css_class("heading");
            let (widget, outer) = self.field_for(&field.label, &field.text, field.one_line);
            widget.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[label
                .upcast_ref::<gtk4::Accessible>(
            )])]);
            (label, widget, outer)
        });
        // An answer stands under what it answers; a note's own words where the note's words were.
        let answers = !shown.words.is_empty();
        if answers && let Some(reading) = &reading {
            inside.append(reading);
        }
        if let Some((label, _, outer)) = &field {
            inside.append(label);
            inside.append(outer);
        }
        if !answers && let Some(reading) = &reading {
            inside.append(reading);
        }
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        let mut first = None;
        for shown in &shown.buttons {
            let button = self.box_button(shown);
            first.get_or_insert_with(|| button.clone());
            row.append(&button);
        }
        inside.append(&row);
        let keys = gtk4::EventControllerKey::new();
        let me = self.me.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            let me = me.clone();
            glib::idle_add_local_once(move || {
                with(&me, |host| {
                    host.at_the_note_box(|noting, _, _| noting.leave());
                });
            });
            glib::Propagation::Stop
        });
        frame.add_controller(keys);
        keep_from_the_page(&frame);
        self.ui.fixed.put(&frame, 0.0, 0.0);
        let takes: gtk4::Widget = match (&field, first) {
            (Some((_, widget, _)), _) => widget.clone(),
            (None, Some(button)) => button,
            (None, None) => frame.clone().upcast(),
        };
        self.note_box = Some(NoteBox {
            frame,
            place: [0.0; 4],
            built: shown.clone(),
            reading,
            #[cfg(test)]
            field: field.map(|(_, widget, _)| widget),
        });
        // From an idle: after GTK's own handling of the press that opened it.
        glib::idle_add_local_once(move || {
            takes.grab_focus();
        });
    }

    /// The text field, and what is put on the box for it: several lines that scroll, or one.
    fn field_for(&self, name: &str, text: &str, one_line: bool) -> (gtk4::Widget, gtk4::Widget) {
        let me = self.me.clone();
        let typed = move |text: String| {
            with(&me, |host| {
                let noting = &mut host.state.showing.noting;
                let text = c_text::typed_over(noting.text(), &text);
                noting.typed(text);
            });
        };
        if one_line {
            let entry = gtk4::Entry::new();
            entry.set_text(&c_text::shown(text));
            entry.connect_changed(move |entry| typed(entry.text().into()));
            let me = self.me.clone();
            entry.connect_activate(move |_| keep_later(&me));
            entry.update_property(&[gtk4::accessible::Property::Label(name)]);
            return (entry.clone().upcast(), entry.upcast());
        }
        let view = gtk4::TextView::new();
        view.set_wrap_mode(gtk4::WrapMode::WordChar);
        view.set_accepts_tab(false);
        for margin in [
            gtk4::TextView::set_left_margin,
            gtk4::TextView::set_right_margin,
            gtk4::TextView::set_top_margin,
        ] {
            margin(&view, 6);
        }
        let buffer = view.buffer();
        buffer.set_text(&c_text::shown(text));
        buffer.place_cursor(&buffer.end_iter());
        buffer.connect_changed(move |buffer| {
            let (start, end) = buffer.bounds();
            typed(buffer.text(&start, &end, true).into());
        });
        let me = self.me.clone();
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, held| {
            let enter = matches!(key, gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter);
            if !enter || !held.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
                return glib::Propagation::Proceed;
            }
            keep_later(&me);
            glib::Propagation::Stop
        });
        view.add_controller(keys);
        view.update_property(&[gtk4::accessible::Property::Label(name)]);
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_has_frame(true);
        scroller.set_min_content_height(FIELD);
        scroller.set_child(Some(&view));
        (view.upcast(), scroller.upcast())
    }

    /// One of the box's buttons: a tick is one a screen reader hears on and off.
    fn box_button(&self, shown: &noting::ShownButton) -> gtk4::Widget {
        let which = shown.button;
        let me = self.me.clone();
        let press = move || {
            let me = me.clone();
            glib::idle_add_local_once(move || {
                with(&me, |host| {
                    host.at_the_note_box(|noting, viewer, preferences| {
                        noting.press(viewer, preferences, which)
                    });
                });
            });
        };
        let button: gtk4::Widget = if let Some(on) = shown.on {
            let tick = gtk4::CheckButton::with_label(which.label());
            tick.set_active(on);
            tick.connect_toggled(move |_| press());
            tick.upcast()
        } else {
            let button = gtk4::Button::with_label(which.label());
            button.connect_clicked(move |_| press());
            if which == Button::Keep {
                button.add_css_class("suggested-action");
            } else {
                button.add_css_class("flat");
            }
            button.upcast()
        };
        // not a repair: a button that can be pressed says what it will do.
        button.set_tooltip_text(Some(shown.dimmed.unwrap_or(which.tip())));
        button.set_sensitive(shown.dimmed.is_none());
        button
    }

    /// Something done at the box, and the box as it is afterwards.
    pub(super) fn at_the_note_box(
        &mut self,
        done: impl FnOnce(
            &mut noting::Noting,
            &dyn viewer_host::answering::Answering,
            &mut viewer_host::Preferences,
        ) -> noting::Came,
    ) {
        noting::at_the_box(self, done);
        self.mind_the_popups();
        self.refresh_chrome();
    }

    /// The popups and the box placed as the viewer answers them now.
    pub(super) fn mind_the_popups(&mut self) {
        let popups = viewer_host::popup::open(&self.state.viewer);
        let popups = noting::beside_the_popups(&mut self.state, popups);
        self.place_popups(&popups);
        self.place_the_note_box();
        self.show_the_strip();
    }

    /// Words were marked: the bar comes beside them where there is a place for it.
    pub(super) fn words_were_marked(&mut self, by: By) {
        self.put_the_bar_away();
        let offered = marked_bar::offered(&self.state.viewer, &super::context_menu::has);
        if offered.is_empty() || self.state.presenting.full_screen() {
            return;
        }
        let row = self.bar_of(&offered);
        self.ui.fixed.put(&row, 0.0, 0.0);
        let (_, wide, ..) = row.measure(gtk4::Orientation::Horizontal, -1);
        let (_, tall, ..) = row.measure(gtk4::Orientation::Vertical, -1);
        let scale = self.scale;
        let page = &self.ui.page_area;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "places inside a window, far inside f32's exact integers"
        )]
        let place = {
            let device = |length: i32| (f64::from(length) * scale) as f32;
            #[expect(
                clippy::cast_precision_loss,
                reason = "the height of two rows of a window"
            )]
            let above = self.over_the_page() as f32;
            let room = (
                0.0,
                above,
                device(page.width()),
                (device(page.height()) - above).max(0.0),
            );
            self.state.showing.marked_bar.after_marking(
                &self.state.viewer,
                by,
                (device(wide), device(tall)),
                room,
                scale as f32,
            )
        };
        let Some((x, y)) = place else {
            self.ui.fixed.remove(&row);
            return;
        };
        self.ui
            .fixed
            .move_(&row, f64::from(x) / scale, f64::from(y) / scale);
        self.state.trace.say(
            Topic::Events,
            format_args!("the bar at the marked words is up at {x:.0} {y:.0}"),
        );
        self.bar = Some(Bar { row });
    }

    /// Whether the keyboard is in a note's box.
    pub(super) fn the_note_box_has_the_keyboard(&self) -> bool {
        self.note_box.as_ref().is_some_and(|there| {
            there.has_the_keyboard(GtkWindowExt::focus(&self.ui.window).as_ref())
        })
    }

    /// Whether the point, in the page area's own coordinates, is on a note's box or on the bar.
    pub(super) fn on_a_note(&self, x: f64, y: f64) -> bool {
        let Some(picked) = self.ui.page_area.pick(x, y, gtk4::PickFlags::DEFAULT) else {
            return false;
        };
        let over = |frame: &gtk4::Box| picked == *frame || picked.is_ancestor(frame);
        self.note_box
            .as_ref()
            .is_some_and(|there| over(&there.frame))
            || self.bar.as_ref().is_some_and(|bar| over(&bar.row))
    }

    /// Whether the keyboard is in the bar at the marked words.
    pub(super) fn the_bar_has_the_keyboard(&self) -> bool {
        let focused = GtkWindowExt::focus(&self.ui.window);
        self.bar
            .as_ref()
            .is_some_and(|bar| focused.is_some_and(|focused| focused.is_ancestor(&bar.row)))
    }

    /// The bar with these commands of the table.
    fn bar_of(&self, offered: &[usize]) -> gtk4::Box {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        for class in ["background", "frame", "quorra-note"] {
            row.add_css_class(class);
        }
        row.set_accessible_role(gtk4::AccessibleRole::Toolbar);
        row.update_property(&[gtk4::accessible::Property::Label(marked_bar::NAME)]);
        for &index in offered {
            let entry = &ENTRIES[index];
            let button = gtk4::Button::new();
            match picture(entry.label, PictureSize::Row) {
                Some(picture) => button.set_child(Some(&picture)),
                None => button.set_label(entry.label),
            }
            button.add_css_class("flat");
            // The page keeps the keyboard; Tab brings it here.
            button.set_focus_on_click(false);
            button.set_tooltip_text(Some(&super::tools::tip(entry, "")));
            button.update_property(&[gtk4::accessible::Property::Label(entry.label)]);
            let me = self.me.clone();
            button.connect_clicked(move |_| {
                let me = me.clone();
                glib::idle_add_local_once(move || {
                    with(&me, |host| {
                        host.put_the_bar_away();
                        host.choose_command(index);
                    });
                });
            });
            row.append(&button);
        }
        let keys = gtk4::EventControllerKey::new();
        let me = self.me.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            let me = me.clone();
            glib::idle_add_local_once(move || {
                with(&me, |host| {
                    host.put_the_bar_away();
                });
            });
            glib::Propagation::Stop
        });
        row.add_controller(keys);
        keep_from_the_page(&row);
        row
    }

    /// The bar goes. Whether it was up.
    pub(super) fn put_the_bar_away(&mut self) -> bool {
        self.state.showing.marked_bar.put_away();
        let Some(gone) = self.bar.take() else {
            return false;
        };
        let focused = GtkWindowExt::focus(&self.ui.window);
        let had_it = focused.is_some_and(|focused| focused.is_ancestor(&gone.row));
        self.ui.fixed.remove(&gone.row);
        if had_it {
            self.ui.page_area.grab_focus();
        }
        true
    }

    /// Tab with the bar up: the keyboard goes into it. Whether it did.
    pub(super) fn tab_into_the_bar(&self) -> bool {
        self.bar
            .as_ref()
            .and_then(|bar| bar.row.first_child())
            .is_some_and(|first| first.grab_focus())
    }

    /// The pointer moved with no button down, to `at` in device pixels.
    pub(super) fn the_pointer_leaves_the_bar(&mut self, at: (f32, f32)) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale, a small number"
        )]
        let scale = self.scale as f32;
        if self.bar.is_some() && self.state.showing.marked_bar.pointer_at(at, scale) {
            self.put_the_bar_away();
        }
    }
}

/// *Keep*, once GTK is done with the key.
fn keep_later(me: &std::rc::Weak<std::cell::RefCell<Host>>) {
    let me = me.clone();
    glib::idle_add_local_once(move || {
        with(&me, |host| {
            host.at_the_note_box(|noting, viewer, preferences| {
                noting.press(viewer, preferences, Button::Keep)
            });
        });
    });
}

/// `length` around `inside` on every side.
fn around(inside: &impl IsA<gtk4::Widget>, length: i32) {
    inside.set_margin_top(length);
    inside.set_margin_bottom(length);
    inside.set_margin_start(length);
    inside.set_margin_end(length);
}

/// A label that wraps within the box and can be marked and copied.
fn words(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(None);
    label.set_text(&c_text::shown(text));
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_max_width_chars(1);
    label.set_hexpand(true);
    label.set_xalign(0.0);
    label
}

/// Who and when, over what they say.
fn head(who: &str, when: &str) -> gtk4::Box {
    let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let name = gtk4::Label::new(Some(who));
    name.add_css_class("heading");
    name.set_ellipsize(pango::EllipsizeMode::End);
    name.set_xalign(0.0);
    name.set_hexpand(true);
    head.append(&name);
    let time = gtk4::Label::new(Some(when));
    time.add_css_class("dim-label");
    time.set_ellipsize(pango::EllipsizeMode::End);
    head.append(&time);
    head
}

/// What the comment says, its states and its answers, in a part that scrolls; nothing where it has none
/// of these.
fn reading(shown: &Shown) -> Option<gtk4::ScrolledWindow> {
    if shown.words.is_empty() && shown.states.is_empty() && shown.thread.is_empty() {
        return None;
    }
    let said = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    if !shown.words.is_empty() {
        let label = words(&shown.words);
        label.set_selectable(true);
        label.set_can_focus(false);
        said.append(&label);
    }
    for state in &shown.states {
        let label = words(state);
        label.add_css_class("dim-label");
        said.append(&label);
    }
    for line in &shown.thread {
        let answer = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let deep = i32::try_from(line.depth).unwrap_or(4).saturating_add(1);
        answer.set_margin_start(deep.saturating_mul(14));
        answer.append(&head(
            if line.who.is_empty() {
                "Answer"
            } else {
                &line.who
            },
            &line.when,
        ));
        if !line.words.is_empty() {
            let label = words(&line.words);
            label.set_selectable(true);
            label.set_can_focus(false);
            answer.append(&label);
        }
        for state in &line.states {
            let label = words(state);
            label.add_css_class("dim-label");
            answer.append(&label);
        }
        said.append(&answer);
    }
    if let Some(more) = shown.left_out() {
        said.append(&words(&more));
    }
    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(TALLEST);
    scroller.set_child(Some(&said));
    Some(scroller)
}

/// A length GTK measured, as the boundary's kind of number.
#[expect(
    clippy::cast_precision_loss,
    reason = "a length inside a window, far inside f32's exact integers"
)]
const fn logical_length(length: i32) -> f32 {
    length as f32
}

/// What the page has of its own for the right button and the wheel stays away from `widget`. The first
/// button is told apart by [`Host::on_a_note`]: claimed here, it would be lost to the buttons inside.
fn keep_from_the_page(widget: &gtk4::Box) {
    let press = gtk4::GestureClick::new();
    press.set_button(0);
    press.connect_pressed(|press, _, _, _| {
        if press.current_button() != gtk4::gdk::BUTTON_PRIMARY {
            press.set_state(gtk4::EventSequenceState::Claimed);
        }
    });
    widget.add_controller(press);
    // A wheel over it scrolls what it holds, and not the page.
    let wheel = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
    wheel.connect_scroll(|_, _, _| glib::Propagation::Stop);
    widget.add_controller(wheel);
}
