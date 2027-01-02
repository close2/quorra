//! The dialogue of *Make Smaller…* and of the archive's three steps (ADRs 11587, 11667):
//! `viewer_host::smaller` says which rows there are and what each holds, and this draws them with GTK's own controls and hands back what a person did.
//!
//! The sizes arrive while it is open. A row that stays is changed where it stands, so that neither the
//! keyboard nor a screen reader loses its place; the rows are made anew only where others came or went.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_host::native_window::NativeWindow;
use viewer_host::smaller::{CLOSE, Did, Id, Kind, Picture, Row, STOP, Shown, Slice};

use super::{Host, with};

/// How high the bar is.
const BAR: i32 = 18;

/// What marks a row that leads somewhere, for the key that follows it.
const LEADS: &str = "leads";

/// How wide a colour beside a share's name is.
const SWATCH: i32 = 12;

impl Host {
    /// The dialogue as it is now: put up, changed, or taken down.
    pub(super) fn draw_the_smaller(&mut self) {
        let Some(making) = &self.state.smaller else {
            if let Some(up) = self.ui.smaller.take() {
                up.window.destroy();
            }
            return;
        };
        let shown = making.shown();
        if let Some(up) = &self.ui.smaller {
            up.show(&shown);
            return;
        }
        let (did, goes, gone) = (self.me.clone(), self.me.clone(), self.me.clone());
        let up = Dialogue::put_up(
            self.ui.window.upcast_ref(),
            &shown,
            Rc::new(move |what| with(&did, |host| host.smaller_did(what))),
            move || with(&goes, NativeWindow::smaller_goes),
            {
                let back = self.me.clone();
                move || {
                    let mut went = false;
                    with(&back, |host| went = host.smaller_goes_back());
                    went
                }
            },
            move || {
                with(&gone, |host| {
                    host.ui.smaller = None;
                    host.close_smaller();
                });
            },
        );
        self.ui.smaller = Some(up);
    }

    /// The window a dialogue for the place stands over: this one where it is up.
    pub(super) fn over_which_window(&self) -> &gtk4::Window {
        self.ui
            .smaller
            .as_ref()
            .map_or_else(|| self.ui.window.upcast_ref(), |up| &up.window)
    }
}

/// What the dialogue asks of the window, and what it was told that a person did.
type Does = Rc<dyn Fn(Did)>;

/// The dialogue while it is up.
#[derive(Clone)]
pub(crate) struct Dialogue {
    pub(crate) window: gtk4::Window,
    about: gtk4::Box,
    rows: gtk4::Box,
    drawn: Rc<RefCell<Vec<Drawn>>>,
    /// For each several, by its number, a choice of it that is never shown: what the choices there are join.
    /// GTK draws a choice that stands alone as a tick.
    several: Rc<RefCell<Vec<(u8, gtk4::CheckButton)>>>,
    says: gtk4::Label,
    go: gtk4::Button,
    stop: gtk4::Button,
    does: Does,
    /// The size it had before a page was looked at, which takes the room of the window beneath it.
    before_a_page: Rc<Cell<Option<(i32, i32)>>>,
    /// Set while this changes its own controls, whose signals are then not a person's.
    changing: Rc<Cell<bool>>,
}

/// One row as it stands.
struct Drawn {
    row: Row,
    /// All of it.
    whole: gtk4::Widget,
    /// The control the keyboard goes to; `None` for a row that takes none.
    control: Option<gtk4::Widget>,
    title: gtk4::Label,
    value: gtk4::Label,
    sentence: gtk4::Label,
    bar: Option<(gtk4::DrawingArea, Rc<RefCell<Vec<Slice>>>)>,
    arrow: Option<gtk4::Image>,
    page: Option<PageTwice>,
}

/// A page's two drawings, of which one is in sight.
struct PageTwice {
    shows: gtk4::Picture,
    /// Which drawing it is, and the page as it is now and as it will be.
    made: Option<(u64, [gtk4::gdk::MemoryTexture; 2])>,
}

impl PageTwice {
    fn show(&mut self, picture: &Picture) {
        let Some(drawn) = &picture.drawn else {
            self.made = None;
            self.shows.set_paintable(gtk4::gdk::Paintable::NONE);
            return;
        };
        if self
            .made
            .as_ref()
            .is_none_or(|(number, _)| *number != picture.number)
        {
            let of = |dots: &[u8]| {
                gtk4::gdk::MemoryTexture::new(
                    drawn.width.cast_signed(),
                    drawn.height.cast_signed(),
                    gtk4::gdk::MemoryFormat::R8g8b8a8,
                    &gtk4::glib::Bytes::from(dots),
                    usize::try_from(drawn.width).map_or(0, |wide| wide.saturating_mul(4)),
                )
            };
            self.made = Some((picture.number, [of(&drawn.was), of(&drawn.is)]));
        }
        if let Some((_, [was, is])) = &self.made {
            self.shows
                .set_paintable(Some(if picture.original { was } else { is }));
        }
    }
}

impl Dialogue {
    pub(crate) fn put_up(
        parent: &gtk4::Window,
        shown: &Shown,
        does: Does,
        goes: impl Fn() + 'static,
        back: impl Fn() -> bool + 'static,
        gone: impl Fn() + 'static,
    ) -> Self {
        let window = gtk4::Window::new();
        window.set_title(Some(shown.title));
        window.set_modal(true);
        window.set_transient_for(Some(parent));
        // Not larger than the window it stands over. Its height is stated, for most of its rows come after it.
        let tall = parent.height().saturating_mul(4) / 5;
        window.set_default_size(parent.width().clamp(280, 560), tall.clamp(360, 640));
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        column.set_margin_top(12);
        column.set_margin_bottom(12);
        column.set_margin_start(12);
        column.set_margin_end(12);
        let about = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        let rows = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        // The bar for scrolling stands beside the sizes and not on them.
        rows.set_margin_end(14);
        let inside = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        inside.append(&about);
        inside.append(&rows);
        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_hscrollbar_policy(gtk4::PolicyType::Never);
        scrolled.set_vexpand(true);
        // A page that is looked at is as high as its width makes it, and not as low as it could be.
        let view = gtk4::Viewport::new(None::<&gtk4::Adjustment>, None::<&gtk4::Adjustment>);
        view.set_vscroll_policy(gtk4::ScrollablePolicy::Natural);
        view.set_scroll_to_focus(true);
        view.set_child(Some(&inside));
        scrolled.set_child(Some(&view));
        column.append(&scrolled);
        let says = words("");
        says.set_accessible_role(gtk4::AccessibleRole::Status);
        column.append(&says);

        let buttons = gtk4::FlowBox::new();
        buttons.set_selection_mode(gtk4::SelectionMode::None);
        buttons.set_max_children_per_line(3);
        buttons.set_halign(gtk4::Align::End);
        let close = gtk4::Button::with_label(CLOSE);
        let stop = gtk4::Button::with_label(STOP);
        let go = gtk4::Button::with_label(shown.go);
        go.add_css_class("suggested-action");
        for button in [&close, &stop, &go] {
            buttons.append(button);
            // The place in the flow is not a place for the keyboard: the button in it is.
            if let Some(place) = button.parent() {
                place.set_focusable(false);
            }
        }
        column.append(&buttons);
        window.set_child(Some(&column));
        window.set_default_widget(Some(&go));

        let rows_of_it = rows.clone();
        let up = Self {
            window: window.clone(),
            about,
            rows,
            drawn: Rc::default(),
            several: Rc::default(),
            says,
            go: go.clone(),
            stop: stop.clone(),
            does: Rc::clone(&does),
            before_a_page: Rc::default(),
            changing: Rc::default(),
        };
        let closes = window.clone();
        close.connect_clicked(move |_| closes.close());
        stop.connect_clicked(move |_| does(Did::Stopped));
        go.connect_clicked(move |_| goes());
        window.connect_close_request(move |_| {
            gone();
            gtk4::glib::Propagation::Proceed
        });
        keys(&window, &rows_of_it, &go, back);
        super::pressed_at::guard(&window, parent);
        up.show(shown);
        window.present();
        up.keyboard_to(Some(shown.first));
        up
    }

    /// What it shows from now on.
    pub(crate) fn show(&self, shown: &Shown) {
        self.changing.set(true);
        self.make_room(shown);
        while let Some(old) = self.about.first_child() {
            self.about.remove(&old);
        }
        for sentence in &shown.about {
            self.about.append(&words(sentence));
        }
        let had_it = self.keyboard_at().is_some();
        self.show_the_rows(&shown.rows);
        if self.says.text() != shown.says {
            self.says.set_text(&shown.says);
        }
        // Said before it is greyed: a button that is not to be pressed has not got the keyboard any more.
        let on_a_button =
            (!shown.works && self.stop.has_focus()) || (!shown.good && self.go.has_focus());
        if self.go.label().as_deref() != Some(shown.go) {
            self.go.set_label(shown.go);
        }
        self.go.set_sensitive(shown.good);
        // The keyboard on a row that went, or on a button that is not to be pressed, would be nowhere.
        if (had_it && self.keyboard_at().is_none()) || on_a_button {
            self.keyboard_to(Some(shown.first));
        }
        self.stop.set_sensitive(shown.works);
        self.changing.set(false);
    }

    /// A page that is looked at has as much room as the window the dialogue stands over, and after it the
    /// dialogue has its own size again.
    fn make_room(&self, shown: &Shown) {
        let looks = (shown.rows.iter()).any(|row| matches!(row.kind, Kind::Picture(_)));
        match (looks, self.before_a_page.get()) {
            (true, None) => {
                let Some(under) = self.window.transient_for() else {
                    return;
                };
                let (wide, tall) = (self.window.width(), self.window.height());
                self.before_a_page.set(Some((wide, tall)));
                self.window
                    .set_default_size(under.width().max(wide), under.height().max(tall));
            }
            (false, Some((wide, tall))) => {
                self.before_a_page.set(None);
                self.window.set_default_size(wide, tall);
            }
            (true, Some(_)) | (false, None) => {}
        }
    }

    /// The rows that stay are changed where they stand, those that came are put between them, and those that
    /// went are taken out.
    fn show_the_rows(&self, rows: &[Row]) {
        let mut before = std::mem::take(&mut *self.drawn.borrow_mut());
        before.retain(|drawn| {
            let stays = rows.iter().any(|row| drawn.is_of(row));
            if !stays {
                self.rows.remove(&drawn.whole);
            }
            stays
        });
        let mut before = before.into_iter().peekable();
        let mut now: Vec<Drawn> = Vec::with_capacity(rows.len());
        for row in rows {
            let drawn = if let Some(mut stays) = before.next_if(|drawn| drawn.is_of(row)) {
                if stays.row != *row {
                    stays.change(row);
                }
                stays
            } else {
                let came = self.drawn(row);
                self.rows
                    .insert_child_after(&came.whole, now.last().map(|last| &last.whole));
                came
            };
            now.push(drawn);
        }
        *self.drawn.borrow_mut() = now;
    }

    /// Row `row`, which stands nowhere yet.
    fn drawn(&self, row: &Row) -> Drawn {
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let mut drawn = Drawn {
            row: row.clone(),
            whole: column.clone().upcast(),
            control: None,
            title: words(""),
            value: words(""),
            sentence: words(""),
            bar: None,
            arrow: None,
            page: None,
        };
        drawn.title.set_hexpand(true);
        drawn.value.set_xalign(1.0);
        drawn.value.set_wrap_mode(pango::WrapMode::Word);
        drawn.value.set_justify(gtk4::Justification::Right);
        drawn.sentence.add_css_class("dim-label");
        let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        if let Kind::Part { shade, .. } | Kind::Rest { shade } = row.kind {
            line.append(&swatch(shade));
        }
        line.append(&drawn.title);
        line.append(&drawn.value);
        let arrow = match row.kind {
            Kind::Part { .. } | Kind::More(_) => Some("pan-end-symbolic"),
            Kind::Opens { back: true } => Some("go-previous-symbolic"),
            Kind::Opens { back: false } => Some("go-next-symbolic"),
            _ => None,
        };
        if let Some(arrow) = arrow {
            let arrow = gtk4::Image::from_icon_name(arrow);
            line.append(&arrow);
            drawn.arrow = Some(arrow);
        }
        column.append(&line);
        column.append(&drawn.sentence);
        match &row.kind {
            Kind::Bar(slices) => {
                drawn.title.add_css_class("heading");
                let (bar, held) = bar(slices);
                column.append(&bar);
                drawn.bar = Some((bar, held));
            }
            Kind::Part { .. } | Kind::More(_) | Kind::Opens { .. } => {
                let button = gtk4::Button::new();
                button.add_css_class("flat");
                if matches!(row.kind, Kind::Opens { .. }) {
                    button.add_css_class(LEADS);
                }
                button.set_child(Some(&column));
                self.presses(row.id, &button);
                drawn.is_the_control(&button);
            }
            Kind::Choice { of, .. } => {
                drawn.title.add_css_class("heading");
                let choice = gtk4::CheckButton::new();
                choice.set_child(Some(&column));
                choice.set_group(Some(&self.one_of(*of)));
                self.toggles(row.id, &choice, true);
                drawn.is_the_control(&choice);
            }
            Kind::Barred => {
                drawn.title.add_css_class("dim-label");
                column.set_margin_start(16);
                let barred = is_read(&column, gtk4::AccessibleRole::Radio);
                barred.update_state(&[gtk4::accessible::State::Disabled(true)]);
                drawn.is_the_control(&barred);
            }
            Kind::Tick(_) => {
                drawn.title.add_css_class("heading");
                let tick = gtk4::CheckButton::new();
                tick.set_child(Some(&column));
                self.toggles(row.id, &tick, false);
                drawn.is_the_control(&tick);
            }
            Kind::Line(typed) => {
                let entry = self.entry(row.id, typed);
                line.append(&entry);
                column.set_margin_start(28);
                drawn.control = Some(entry.upcast());
            }
            Kind::Rest { .. } | Kind::Words => {
                // Under the names of the shares, which are buttons and have room about them.
                column.set_margin_start(10);
                column.set_margin_end(34);
            }
            Kind::Picture(_) => {
                drawn.title.add_css_class("heading");
                let (page, shows) = self.page(row.id, &column);
                drawn.page = Some(shows);
                drawn.is_the_control(&page);
            }
            Kind::One => {
                column.set_margin_start(20);
                column.set_margin_end(24);
                let one = is_read(&column, gtk4::AccessibleRole::Group);
                drawn.is_the_control(&one);
            }
        }
        drawn.change(row);
        drawn
    }

    /// The line of the row `id`, in which `typed` stands.
    fn entry(&self, id: Id, typed: &str) -> gtk4::Entry {
        let entry = gtk4::Entry::new();
        entry.set_text(typed);
        entry.set_input_purpose(gtk4::InputPurpose::Number);
        entry.set_activates_default(true);
        entry.set_width_chars(8);
        entry.set_max_width_chars(8);
        let (does, changing) = (Rc::clone(&self.does), Rc::clone(&self.changing));
        entry.connect_changed(move |entry| {
            if !changing.get() {
                does(Did::Typed(id, entry.text().into()));
            }
        });
        entry
    }

    /// The row of a page, of which `words` say which drawing is in sight. The space bar and the pointer show the
    /// other for as long as they are held, and a row that loses the keyboard meanwhile lets go.
    fn page(&self, id: Id, words: &gtk4::Box) -> (gtk4::Box, PageTwice) {
        let shows = gtk4::Picture::new();
        shows.set_can_shrink(true);
        shows.set_content_fit(gtk4::ContentFit::ScaleDown);
        shows.set_halign(gtk4::Align::Start);
        words.append(&shows);
        let page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .accessible_role(gtk4::AccessibleRole::Img)
            .focusable(true)
            .build();
        page.append(words);
        let down = Rc::new(Cell::new(false));
        let holds = {
            let (does, changing) = (Rc::clone(&self.does), Rc::clone(&self.changing));
            Rc::new(move |is: bool| {
                // A key that is held is told again and again, and a page that is taken out lets go of nothing.
                if down.replace(is) != is && !changing.get() {
                    does(Did::Held(id, is));
                }
            })
        };
        let keys = gtk4::EventControllerKey::new();
        let (presses, lets_go) = (Rc::clone(&holds), Rc::clone(&holds));
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::space {
                return gtk4::glib::Propagation::Proceed;
            }
            presses(true);
            gtk4::glib::Propagation::Stop
        });
        keys.connect_key_released(move |_, key, _, _| {
            if key == gtk4::gdk::Key::space {
                lets_go(false);
            }
        });
        page.add_controller(keys);
        let pointer = gtk4::GestureClick::new();
        let (presses, lets_go, taken) = (Rc::clone(&holds), Rc::clone(&holds), Rc::clone(&holds));
        let takes_the_keyboard = page.downgrade();
        pointer.connect_pressed(move |_, _, _, _| {
            if let Some(page) = takes_the_keyboard.upgrade() {
                page.grab_focus();
            }
            presses(true);
        });
        pointer.connect_released(move |_, _, _, _| lets_go(false));
        pointer.connect_cancel(move |_, _| taken(false));
        shows.add_controller(pointer);
        let keyboard = gtk4::EventControllerFocus::new();
        keyboard.connect_leave(move |_| holds(false));
        page.add_controller(keyboard);
        (page, PageTwice { shows, made: None })
    }

    /// The choice never shown of the several `of`.
    fn one_of(&self, of: u8) -> gtk4::CheckButton {
        let mut several = self.several.borrow_mut();
        if let Some((_, one)) = several.iter().find(|(number, _)| *number == of) {
            return one.clone();
        }
        let one = gtk4::CheckButton::new();
        several.push((of, one.clone()));
        one
    }

    fn presses(&self, id: Id, button: &gtk4::Button) {
        let does = Rc::clone(&self.does);
        button.connect_clicked(move |_| does(Did::Pressed(id)));
    }

    /// Hands on that `check` was set, and for a tick that it was taken away too.
    fn toggles(&self, id: Id, check: &gtk4::CheckButton, only_set: bool) {
        let (does, changing) = (Rc::clone(&self.does), Rc::clone(&self.changing));
        check.connect_toggled(move |check| {
            if !changing.get() && (check.is_active() || !only_set) {
                does(Did::Pressed(id));
            }
        });
    }

    /// The row the keyboard is in.
    fn keyboard_at(&self) -> Option<Id> {
        let at = GtkWindowExt::focus(&self.window)?;
        self.drawn.borrow().iter().find_map(|drawn| {
            let control = drawn.control.as_ref()?;
            (at == *control || at.is_ancestor(control)).then_some(drawn.row.id)
        })
    }

    /// Gives the keyboard to the row `id`, where it is there.
    fn keyboard_to(&self, id: Option<Id>) {
        let drawn = self.drawn.borrow();
        let control = drawn
            .iter()
            .find(|drawn| Some(drawn.row.id) == id)
            .and_then(|drawn| drawn.control.clone());
        // Taking the keyboard may be heard by who asks for the rows.
        drop(drawn);
        if let Some(control) = control {
            control.grab_focus();
        }
    }
}

impl Drawn {
    /// All of the row is `control`, which the keyboard goes to.
    fn is_the_control(&mut self, control: &impl IsA<gtk4::Widget>) {
        self.whole = control.clone().upcast();
        self.control = Some(control.clone().upcast());
    }

    /// Whether it is what `row` is drawn as, whatever that says now.
    fn is_of(&self, row: &Row) -> bool {
        self.row.id == row.id
            && std::mem::discriminant(&self.row.kind) == std::mem::discriminant(&row.kind)
    }

    /// The row says from now on what `row` does.
    fn change(&mut self, row: &Row) {
        for (label, words) in [
            (&self.title, &row.title),
            (&self.value, &row.value),
            (&self.sentence, &row.sentence),
        ] {
            label.set_text(words);
            label.set_visible(!words.is_empty());
        }
        match &row.kind {
            Kind::Bar(slices) => {
                if let Some((bar, held)) = &self.bar {
                    held.borrow_mut().clone_from(slices);
                    bar.queue_draw();
                }
            }
            Kind::Part { open, .. } | Kind::More(open) => {
                if let Some(arrow) = &self.arrow {
                    let name = if *open {
                        "pan-down-symbolic"
                    } else {
                        "pan-end-symbolic"
                    };
                    arrow.set_icon_name(Some(name));
                }
                if let Some(control) = &self.control {
                    control.update_state(&[gtk4::accessible::State::Expanded(Some(*open))]);
                }
            }
            Kind::Choice { on, .. } | Kind::Tick(on) => {
                if let Some(check) = self.control.and_downcast_ref::<gtk4::CheckButton>() {
                    check.set_active(*on);
                }
            }
            Kind::Picture(picture) => {
                if let Some(page) = &mut self.page {
                    page.show(picture);
                }
            }
            // What is typed is the person's: it is not written over while they type.
            Kind::Line(_)
            | Kind::Rest { .. }
            | Kind::One
            | Kind::Words
            | Kind::Opens { .. }
            | Kind::Barred => {}
        }
        if let Some(control) = &self.control {
            let name = [row.title.as_str(), &row.value]
                .into_iter()
                .filter(|words| !words.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            control.update_property(&[
                gtk4::accessible::Property::Label(&name),
                gtk4::accessible::Property::Description(&row.sentence),
            ]);
        }
        self.row = row.clone();
    }
}

/// `column` as a row that is there to be read: Tab reaches it, so that a keyboard scrolls to it and a screen
/// reader says it, and its press does nothing.
fn is_read(column: &gtk4::Box, role: gtk4::AccessibleRole) -> gtk4::Button {
    let row = gtk4::Button::builder()
        .accessible_role(role)
        .child(column)
        .build();
    row.add_css_class("flat");
    row
}

/// Words on as many lines as they need.
fn words(words: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(words));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label
}

/// The bar, and what it draws. The rows beneath it say the same in words, so it is a picture to a screen
/// reader and nothing more.
fn bar(slices: &[Slice]) -> (gtk4::DrawingArea, Rc<RefCell<Vec<Slice>>>) {
    let held = Rc::new(RefCell::new(slices.to_vec()));
    let bar = gtk4::DrawingArea::builder()
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .content_height(BAR)
        .hexpand(true)
        .build();
    let draws = Rc::clone(&held);
    bar.set_draw_func(move |_, to, wide, tall| {
        let mut from = 0.0;
        for slice in draws.borrow().iter() {
            let across = f64::from(wide) * f64::from(slice.wide) / 1000.0;
            colour(to, slice.shade);
            to.rectangle(from, 0.0, across, f64::from(tall));
            // A drawing that fails says so to its own context, and there is no other to draw with.
            let _ = to.fill();
            from += across;
        }
    });
    (bar, held)
}

/// The colour a share has in the bar, beside its name.
fn swatch(shade: (u8, u8, u8)) -> gtk4::DrawingArea {
    let swatch = gtk4::DrawingArea::builder()
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .content_width(SWATCH)
        .content_height(SWATCH)
        .valign(gtk4::Align::Center)
        .build();
    swatch.set_draw_func(move |_, to, wide, tall| {
        colour(to, shade);
        to.rectangle(0.0, 0.0, f64::from(wide), f64::from(tall));
        let _ = to.fill();
    });
    swatch
}

impl std::fmt::Debug for Dialogue {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // What it asks of the window is a closure, which says nothing of itself.
        to.debug_struct("Dialogue").finish_non_exhaustive()
    }
}

fn colour(to: &gtk4::cairo::Context, (red, green, blue): (u8, u8, u8)) {
    let part = |of: u8| f64::from(of) / 255.0;
    to.set_source_rgb(part(red), part(green), part(blue));
}

/// Enter and Escape: the one goes on where there is a file, or to where a row leads; the other goes `back` from
/// a page that is looked at, and puts the dialogue away where there is none.
fn keys(
    window: &gtk4::Window,
    rows: &gtk4::Box,
    go: &gtk4::Button,
    back: impl Fn() -> bool + 'static,
) {
    // Before the widgets: a row with the keyboard takes Enter for itself, where the space bar is what sets or
    // opens it and Enter goes on, as in the dialogues that are a list and in quorra's own window.
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let (dialogue, rows, go) = (window.clone(), rows.clone(), go.clone());
    keys.connect_key_pressed(move |_, key, _, _| {
        let enter = matches!(key, gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter);
        let on_a_row = GtkWindowExt::focus(&dialogue).is_some_and(|at| at.is_ancestor(&rows));
        let leads = GtkWindowExt::focus(&dialogue).is_some_and(|at| at.has_css_class(LEADS));
        if enter && on_a_row && !leads {
            if go.is_sensitive() {
                go.emit_clicked();
            }
            return gtk4::glib::Propagation::Stop;
        }
        if key == gtk4::gdk::Key::Escape {
            if !back() {
                dialogue.close();
            }
            return gtk4::glib::Propagation::Stop;
        }
        gtk4::glib::Propagation::Proceed
    });
    window.add_controller(keys);
}
