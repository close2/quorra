//! The dialogue of settings in GTK's own controls (ADR 11346).
//!
//! What it holds is `viewer_host::settings_dialogue`'s: this file makes a control of each row and hands
//! back what a person did in it, for the window and for the confined window alike. A change holds as it
//! is made, so there is no button to take them in.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use viewer_host::kept_settings::Name;
use viewer_host::settings_dialogue::{
    CHOOSE, CHOOSE_TITLE, Given, Holds, Page, Row, TextKind, Which,
};

/// How wide the dialogue has to be, in points, for the names of its pages to stand beside them.
const BESIDE: i32 = 700;

/// What is asked for one row: its setting and what was done, answered with why it cannot be.
pub(crate) type Giving = Rc<dyn Fn(Name, Given<'_>) -> Result<(), String>>;

/// What the dialogue asks of the window it stands over.
#[derive(Clone)]
pub(crate) struct Asks {
    /// A row was changed.
    pub(crate) given: Giving,
    /// The rows as they are now.
    pub(crate) pages: Rc<dyn Fn() -> Vec<Page>>,
    /// The page at this place is to be as it was before anybody changed it.
    pub(crate) back: Rc<dyn Fn(usize)>,
    /// The settings are wanted, at this page.
    pub(crate) leads: Rc<dyn Fn(usize)>,
    /// A sentence is to be said by the window.
    pub(crate) say: Rc<dyn Fn(&str)>,
}

/// The control of one row.
#[derive(Clone)]
enum Control {
    Choice(gtk4::DropDown),
    Switch(gtk4::Switch),
    Text(gtk4::Entry),
    /// What cannot be changed here: its value, which the keyboard reaches so that it is read out.
    Fixed(gtk4::Label),
}

/// One row on the screen.
#[derive(Clone)]
struct Shown {
    name: Name,
    control: Control,
    /// Why what was written was not taken, under the row.
    refused: gtk4::Label,
}

/// What looks at the settings again in one window: whether that window is still there.
type Looks = Rc<dyn Fn() -> bool>;

thread_local! {
    /// The windows that hear what another one changes, on GTK's own thread: no `Rc` may go to the
    /// thread that waits, so what it queues is a call to [`heard`], which finds them here.
    static HEARING: RefCell<Vec<Looks>> = const { RefCell::new(Vec::new()) };
}

/// What takes another window's change of the settings to `look` in the window `me`, called on the
/// thread that waits for one. `look` answers `false` where the window is inside a turn of its own, and
/// is asked again a moment later.
pub(crate) fn hears<W: 'static>(
    me: &Weak<W>,
    look: fn(&Rc<W>) -> bool,
) -> Box<dyn FnMut() -> bool + Send> {
    let me = me.clone();
    HEARING.with(|hearing| {
        hearing
            .borrow_mut()
            .push(Rc::new(move || look_or_later(&me, look)));
    });
    Box::new(|| {
        crate::host::on_gtk_s_thread(heard);
        true
    })
}

/// Every window of this thread looks, and those that are gone are forgotten.
fn heard() {
    let windows: Vec<_> = HEARING.with(|hearing| hearing.borrow().clone());
    let gone: Vec<_> = windows.iter().filter(|look| !look()).collect();
    if !gone.is_empty() {
        HEARING.with(|hearing| {
            hearing
                .borrow_mut()
                .retain(|look| !gone.iter().any(|gone| Rc::ptr_eq(gone, look)));
        });
    }
}

/// `look` in the window, now or a moment later: whether the window is still there.
fn look_or_later<W: 'static>(me: &Weak<W>, look: fn(&Rc<W>) -> bool) -> bool {
    let Some(window) = me.upgrade() else {
        return false;
    };
    if !look(&window) {
        let me = me.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(20), move || {
            look_or_later(&me, look);
        });
    }
    true
}

/// The dialogue while it is up.
#[derive(Clone)]
pub(crate) struct Dialogue {
    which: Which,
    window: gtk4::Window,
    stack: gtk4::Stack,
    rows: Rc<RefCell<Vec<Shown>>>,
    /// Whether the controls are being set to what holds, which is nothing a person did.
    showing: Rc<Cell<bool>>,
}

impl std::fmt::Debug for Dialogue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Dialogue")
            .field("which", &self.which)
            .finish_non_exhaustive()
    }
}

impl Dialogue {
    /// Puts `which`'s `pages` up over `parent`, at the page at `page`.
    pub(crate) fn put_up(
        parent: &impl IsA<gtk4::Window>,
        which: Which,
        pages: &[Page],
        page: usize,
        asks: &Asks,
    ) -> Self {
        let window = gtk4::Window::new();
        window.set_title(Some(which.title()));
        window.set_transient_for(Some(parent));
        // The levels of one document are asked for over that document.
        window.set_modal(which == Which::ThisDocument);
        window.set_default_size(if pages.len() > 1 { 760 } else { 560 }, 620);
        let stack = gtk4::Stack::new();
        let up = Self {
            which,
            window: window.clone(),
            stack: stack.clone(),
            rows: Rc::default(),
            showing: Rc::new(Cell::new(true)),
        };
        stack.set_hexpand(true);
        stack.set_vexpand(true);
        for (at, page) in pages.iter().enumerate() {
            let child = stack.add_titled(
                &up.page(which, page, at, asks),
                Some(&at.to_string()),
                page.title,
            );
            child.set_name(&at.to_string());
        }
        stack.set_visible_child_name(&page.to_string());
        window.set_child(Some(&with_its_names(&window, &stack, pages)));
        up.show(pages);
        up.closing(asks);
        super::host::closes_on_escape(&window);
        window.present();
        up
    }

    /// Which of the two it is.
    pub(crate) const fn which(&self) -> Which {
        self.which
    }

    /// Whether it is still on the screen.
    pub(crate) fn is_up(&self) -> bool {
        self.window.is_visible()
    }

    /// Comes to the front with the page at `page`.
    pub(crate) fn turn_to(&self, page: usize) {
        self.stack.set_visible_child_name(&page.to_string());
        self.window.present();
    }

    /// Sets the controls to what `pages` say, save the one a person is writing in.
    pub(crate) fn show(&self, pages: &[Page]) {
        self.showing.set(true);
        for shown in self.rows.borrow().iter() {
            let row = pages
                .iter()
                .flat_map(|page| &page.rows)
                .find(|row| row.name == shown.name);
            let Some(row) = row else { continue };
            match (&shown.control, &row.holds) {
                (Control::Choice(list), Holds::Choice { chosen, .. }) => {
                    // not a repair: a list of a few words, whose places all fit.
                    list.set_selected(
                        u32::try_from(*chosen).unwrap_or(gtk4::INVALID_LIST_POSITION),
                    );
                }
                (Control::Switch(switch), Holds::Switch(on)) => switch.set_active(*on),
                (Control::Text(entry), Holds::Text { text, .. }) => {
                    if entry.text() != *text && shown.refused.label().is_empty() {
                        entry.set_text(text);
                    }
                }
                (Control::Fixed(label), _) => label.set_label(row.value()),
                _ => {}
            }
        }
        self.showing.set(false);
    }

    /// One page: its rows, and under them the way back and the way on.
    fn page(&self, which: Which, page: &Page, at: usize, asks: &Asks) -> gtk4::Widget {
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        margins(&column, 18);
        for row in &page.rows {
            if let Some((title, sentence)) = row.under {
                let heading = words(title, &["heading"]);
                heading.set_accessible_role(gtk4::AccessibleRole::Heading);
                heading.set_margin_top(6);
                column.append(&heading);
                column.append(&words(sentence, &["dim-label"]));
            }
            let (widget, shown) = self.row(row, asks);
            column.append(&widget);
            self.rows.borrow_mut().push(shown);
        }
        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);
        scrolled.set_child(Some(&column));

        let (label, tip) = which.back();
        let back = gtk4::Button::with_label(label);
        back.set_tooltip_text(Some(tip));
        back.set_halign(gtk4::Align::Start);
        let (up, asked) = (self.clone(), asks.clone());
        back.connect_clicked(move |_| {
            for shown in up.rows.borrow().iter() {
                shown.refused.set_label("");
                shown.refused.set_visible(false);
            }
            (asked.back)(at);
            up.show(&(asked.pages)());
        });
        let foot = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        margins(&foot, 12);
        foot.append(&back);
        if let Some((label, page)) = which.leads() {
            let on = gtk4::Button::with_label(label);
            on.set_hexpand(true);
            on.set_halign(gtk4::Align::End);
            let (leads, window) = (Rc::clone(&asks.leads), self.window.clone());
            on.connect_clicked(move |_| {
                window.close();
                leads(page);
            });
            foot.append(&on);
        }
        let whole = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        whole.append(&scrolled);
        whole.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        whole.append(&foot);
        whole.upcast()
    }

    /// One row: its name and its sentence, and beside them its control.
    fn row(&self, row: &Row, asks: &Asks) -> (gtk4::Widget, Shown) {
        let said = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        said.set_hexpand(true);
        let title = words(row.title, &[]);
        let sentence = words(row.sentence, &["dim-label", "caption"]);
        said.append(&title);
        said.append(&sentence);
        let refused = words("", &["error", "caption"]);
        refused.set_visible(false);
        let whole = gtk4::Box::new(gtk4::Orientation::Horizontal, 18);
        whole.append(&said);
        let (control, beside): (Control, gtk4::Widget) = match (&row.fixed, &row.holds) {
            (Some(why), _) => {
                said.append(&words(why, &["caption-heading"]));
                let label = gtk4::Label::new(Some(row.value()));
                label.set_wrap(true);
                label.set_max_width_chars(22);
                label.set_selectable(true);
                label.add_css_class("dim-label");
                (Control::Fixed(label.clone()), label.upcast())
            }
            (None, Holds::Choice { words, .. }) => {
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                let list = gtk4::DropDown::from_strings(&words);
                self.gives(&list, "selected", row.name, asks, |list| {
                    Some(Did::Word(usize::try_from(list.selected()).ok()?))
                });
                (Control::Choice(list.clone()), list.upcast())
            }
            (None, Holds::Switch(_)) => {
                let switch = gtk4::Switch::new();
                self.gives(&switch, "active", row.name, asks, |switch| {
                    Some(Did::Switch(switch.is_active()))
                });
                (Control::Switch(switch.clone()), switch.upcast())
            }
            (None, Holds::Text { kind, empty, .. }) => {
                let entry = gtk4::Entry::new();
                entry.set_placeholder_text(Some(empty));
                entry.set_width_chars(20);
                if *kind == TextKind::Number {
                    entry.set_input_purpose(gtk4::InputPurpose::Digits);
                }
                self.writes(&entry, row.name, &refused, asks);
                let beside = if *kind == TextKind::Folder {
                    self.with_a_chooser(&entry, row, &refused, asks)
                } else {
                    entry.clone().upcast()
                };
                (Control::Text(entry), beside)
            }
        };
        beside.set_valign(gtk4::Align::Center);
        whole.append(&beside);
        said.append(&refused);
        let named = match &control {
            Control::Choice(list) => list.upcast_ref::<gtk4::Widget>(),
            Control::Switch(switch) => switch.upcast_ref(),
            Control::Text(entry) => entry.upcast_ref(),
            Control::Fixed(label) => label.upcast_ref(),
        };
        title.set_mnemonic_widget(Some(named));
        named.update_property(&[gtk4::accessible::Property::Description(&row.description())]);
        if matches!(control, Control::Fixed(_)) {
            // A label's own words are its value, which its name must not hide.
            named.update_property(&[gtk4::accessible::Property::Label(&format!(
                "{}: {}",
                row.title,
                row.value()
            ))]);
        } else {
            named.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[title.upcast_ref()],
            )]);
        }
        let shown = Shown {
            name: row.name,
            control,
            refused,
        };
        (whole.upcast(), shown)
    }

    /// `control`'s `property` moved by a person's hand is `name` changed.
    fn gives<Of: IsA<gtk4::Widget>>(
        &self,
        control: &Of,
        property: &str,
        name: Name,
        asks: &Asks,
        did: impl Fn(&Of) -> Option<Did> + 'static,
    ) {
        let (up, asks) = (self.clone(), asks.clone());
        control.connect_notify_local(Some(property), move |control, _| {
            if up.showing.get() {
                return;
            }
            let Some(did) = did(control) else { return };
            if let Err(said) = (asks.given)(name, did.given()) {
                (asks.say)(&said);
            }
            up.show(&(asks.pages)());
        });
    }

    /// What is written in `entry` is taken with Enter and when the keyboard leaves it.
    fn writes(&self, entry: &gtk4::Entry, name: Name, refused: &gtk4::Label, asks: &Asks) {
        let taken = {
            let (up, asks, refused) = (self.clone(), asks.clone(), refused.clone());
            move |entry: &gtk4::Entry| up.written(entry, name, &refused, &asks)
        };
        let entered = taken.clone();
        entry.connect_activate(move |entry| {
            entered(entry);
        });
        // What a reader of the screen says of an entry whose words were not taken.
        entry.update_relation(&[gtk4::accessible::Relation::ErrorMessage(&[
            refused.upcast_ref()
        ])]);
        let left = gtk4::EventControllerFocus::new();
        let of = entry.downgrade();
        left.connect_leave(move |_| {
            if let Some(entry) = of.upgrade() {
                taken(&entry);
            }
        });
        entry.add_controller(left);
    }

    /// Takes in what `entry` holds: whether it is a value of `name`. What is none stays, to be mended,
    /// with the reason under the row.
    fn written(&self, entry: &gtk4::Entry, name: Name, refused: &gtk4::Label, asks: &Asks) -> bool {
        if self.showing.get() || !is_written(name, entry, asks) {
            refused.set_label("");
        } else if let Err(said) = (asks.given)(name, Given::Text(&entry.text())) {
            refused.set_label(&said);
        } else {
            refused.set_label("");
            self.show(&(asks.pages)());
        }
        let fine = refused.label().is_empty();
        refused.set_visible(!fine);
        if fine {
            entry.remove_css_class("error");
            entry.reset_state(gtk4::AccessibleState::Invalid);
        } else {
            entry.add_css_class("error");
            entry.update_state(&[gtk4::accessible::State::Invalid(
                gtk4::AccessibleInvalidState::True,
            )]);
        }
        fine
    }

    /// `entry` with the button that finds a folder for it.
    fn with_a_chooser(
        &self,
        entry: &gtk4::Entry,
        row: &Row,
        refused: &gtk4::Label,
        asks: &Asks,
    ) -> gtk4::Widget {
        let button = gtk4::Button::with_label(CHOOSE);
        button.update_property(&[gtk4::accessible::Property::Label(&format!(
            "{CHOOSE} {}",
            row.title
        ))]);
        let (up, asks, refused, entry_of) =
            (self.clone(), asks.clone(), refused.clone(), entry.clone());
        let name = row.name;
        button.connect_clicked(move |button| {
            let chooser = gtk4::FileDialog::new();
            chooser.set_title(CHOOSE_TITLE);
            chooser.set_modal(true);
            let over = button.root().and_downcast::<gtk4::Window>();
            let (up, asks, refused, entry) =
                (up.clone(), asks.clone(), refused.clone(), entry_of.clone());
            chooser.select_folder(over.as_ref(), gtk4::gio::Cancellable::NONE, move |chosen| {
                match crate::controls::chooser_answered(chosen) {
                    Ok(Some(folder)) => {
                        entry.set_text(&folder.to_string_lossy());
                        up.written(&entry, name, &refused, &asks);
                    }
                    Ok(None) => {}
                    Err(said) => (asks.say)(&said),
                }
            });
        });
        let beside = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        beside.append(entry);
        beside.append(&button);
        beside.upcast()
    }

    /// A text being written when the dialogue goes is taken in too, and said where it is no value.
    fn closing(&self, asks: &Asks) {
        let (up, asks) = (self.clone(), asks.clone());
        self.window.connect_close_request(move |_| {
            let rows = up.rows.borrow().clone();
            for shown in rows {
                if let Control::Text(entry) = &shown.control
                    && !up.written(entry, shown.name, &shown.refused, &asks)
                {
                    (asks.say)(&shown.refused.label());
                }
            }
            glib::Propagation::Proceed
        });
    }
}

/// What a person's hand did in a control.
#[derive(Clone, Copy)]
enum Did {
    Word(usize),
    Switch(bool),
}

impl Did {
    const fn given(self) -> Given<'static> {
        match self {
            Self::Word(at) => Given::Word(at),
            Self::Switch(on) => Given::Switch(on),
        }
    }
}

/// Whether `entry` holds something else than `name` is. An empty text for what is asked when it is
/// first needed is that, and no answer.
fn is_written(name: Name, entry: &gtk4::Entry, asks: &Asks) -> bool {
    (asks.pages)()
        .iter()
        .flat_map(|page| &page.rows)
        .find(|row| row.name == name)
        .is_some_and(
            |row| matches!(&row.holds, Holds::Text { text, .. } if *text != entry.text().trim()),
        )
}

/// `stack` with the names of its pages beside it, and over it as one list where the window is narrow.
/// One page has no names to choose from.
fn with_its_names(window: &gtk4::Window, stack: &gtk4::Stack, pages: &[Page]) -> gtk4::Widget {
    if pages.len() < 2 {
        return stack.clone().upcast();
    }
    let names = gtk4::StackSidebar::new();
    names.set_stack(stack);
    names.set_width_request(190);
    // GTK's own Tab goes through the lines of a list and turns to each, so that the rows of a page before
    // the last could not be reached.
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let into = stack.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let direction = match key {
            gdk::Key::Tab | gdk::Key::KP_Tab => gtk4::DirectionType::TabForward,
            gdk::Key::ISO_Left_Tab => gtk4::DirectionType::TabBackward,
            _ => return glib::Propagation::Proceed,
        };
        if into
            .upgrade()
            .is_some_and(|stack| stack.child_focus(direction))
        {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    names.add_controller(keys);
    let titles: Vec<&str> = pages.iter().map(|page| page.title).collect();
    let list = gtk4::DropDown::from_strings(&titles);
    list.update_property(&[gtk4::accessible::Property::Label("Page")]);
    margins(&list, 12);
    let fits = {
        let (list, names) = (list.clone(), names.clone());
        move |window: &gtk4::Window| {
            let narrow = window.default_width() < BESIDE;
            list.set_visible(narrow);
            names.set_visible(!narrow);
        }
    };
    fits(window);
    window.connect_default_width_notify(fits);
    let of = stack.clone();
    list.connect_selected_notify(move |list| {
        of.set_visible_child_name(&list.selected().to_string());
    });
    let shown = list.clone();
    let follow = move |stack: &gtk4::Stack| {
        if let Some(at) = stack
            .visible_child_name()
            .and_then(|name| name.parse::<u32>().ok())
            && shown.selected() != at
        {
            shown.set_selected(at);
        }
    };
    follow(stack);
    stack.connect_visible_child_name_notify(follow);
    let beside = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    beside.append(&names);
    beside.append(stack);
    let whole = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    whole.append(&list);
    whole.append(&beside);
    whole.upcast()
}

/// A line of words, wrapped, in the theme's `classes`.
fn words(text: &str, classes: &[&str]) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_css_classes(classes);
    label
}

/// `margin` around `widget`.
fn margins(widget: &impl IsA<gtk4::Widget>, margin: i32) {
    widget.set_margin_top(margin);
    widget.set_margin_bottom(margin);
    widget.set_margin_start(margin);
    widget.set_margin_end(margin);
}
