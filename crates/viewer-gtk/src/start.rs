//! The window of `quorra-gtk` started without a document (ADR 11405): *Open…*, a place to drop a file,
//! a tile for each errand that needs no document on the screen ([`errands`]), and the last documents. What it shows and what each press means is [`viewer_host::start`]'s.

mod errands;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, pango};
use viewer_host::remembered::pictures;
use viewer_host::start::{
    DO_NOT_REMEMBER, DROP_HERE, FORGET_ALL, FORGET_ONE, LAST_FILES, LAST_TIME, LOOK_FOR_IT,
    NONE_FOUND, OPEN, SEARCH, Start, TITLE, lines,
};

/// How wide the column is where the window is wider.
const COLUMN: i32 = 520;

/// The room about it.
const ROOM: i32 = 24;

/// Shows the window until a document is chosen in it, or it is closed; `start` holds what was.
///
/// The application is one of its own, over before the document's begins.
pub fn choose(start: &Rc<RefCell<Start>>) -> glib::ExitCode {
    let app = gtk4::Application::new(Some("org.pdfviewer.gtk"), gio::ApplicationFlags::NON_UNIQUE);
    let shown = Rc::clone(start);
    app.connect_activate(move |app| show(app, &shown));
    app.run_with_args(&[] as &[&str])
}

/// The parts that change while the window is up.
struct Window {
    shown: gtk4::ApplicationWindow,
    start: Rc<RefCell<Start>>,
    /// Everything about the last documents.
    remembered: gtk4::Box,
    /// What came of a press that opened nothing.
    says: gtk4::Label,
    /// The rooms of the small pictures that were not looked for yet, the last document's first.
    rooms: RefCell<Vec<(usize, gtk4::Overlay)>>,
    errands: errands::Errands,
}

fn show(app: &gtk4::Application, start: &Rc<RefCell<Start>>) {
    let window = gtk4::ApplicationWindow::new(app);
    window.set_title(Some(TITLE));
    window.set_default_size(720, 640);
    // A key that went down in one of its dialogues may come up here, and is down no longer.
    crate::host::pressed_at::watch(&window);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, ROOM / 2);
    for set in [
        gtk4::Box::set_margin_top,
        gtk4::Box::set_margin_bottom,
        gtk4::Box::set_margin_start,
        gtk4::Box::set_margin_end,
    ] {
        set(&column, ROOM);
    }
    column.set_halign(gtk4::Align::Center);
    column.set_size_request(280, -1);

    let open = gtk4::Button::with_label(OPEN);
    open.add_css_class("suggested-action");
    open.add_css_class("pill");
    open.set_size_request(240, 56);
    open.set_halign(gtk4::Align::Center);
    column.append(&open);
    let drop = words(DROP_HERE);
    drop.set_xalign(0.5);
    drop.add_css_class("dim-label");
    column.append(&drop);
    let about = start.borrow().says();
    if !about.is_empty() {
        let about = words(about);
        about.set_xalign(0.5);
        column.append(&about);
    }
    let says = words("");
    says.set_visible(false);
    column.append(&says);
    let errands = errands::Errands::new();
    column.append(errands.line());
    let remembered = gtk4::Box::new(gtk4::Orientation::Vertical, ROOM / 4);
    column.append(&remembered);

    let scrolled = gtk4::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk4::PolicyType::Never);
    scrolled.set_child(Some(&column));
    window.set_child(Some(&scrolled));

    let me = Rc::new(Window {
        shown: window,
        start: Rc::clone(start),
        remembered,
        says,
        rooms: RefCell::default(),
        errands,
    });
    column.insert_child_after(&errands::tiles(&me), Some(me.errands.line()));
    me.list();
    let clicked = Rc::clone(&me);
    open.connect_clicked(move |_| clicked.choose_a_file());
    let dropped = Rc::clone(&me);
    let target = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    target.connect_drop(move |_, value, _, _| {
        let Ok(files) = value.get::<gdk::FileList>() else {
            return false;
        };
        let named: Vec<String> = files.files().iter().map(|file| file.uri().into()).collect();
        let answer = dropped.start.borrow_mut().dropped(&named);
        match answer {
            Ok(()) => dropped.shown.close(),
            Err(why) => dropped.say(&why),
        }
        true
    });
    me.shown.add_controller(target);
    let pressed = Rc::clone(&me);
    let keys = gtk4::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, held| {
        if key == gdk::Key::o && held.contains(gdk::ModifierType::CONTROL_MASK) {
            pressed.choose_a_file();
        } else if key == gdk::Key::Escape
            || (key == gdk::Key::w && held.contains(gdk::ModifierType::CONTROL_MASK))
        {
            pressed.shown.close();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    me.shown.add_controller(keys);
    open.grab_focus();
    me.shown.present();
    // One that the command line began is read already.
    me.errand();
}

impl Window {
    /// Shows the last documents, or nothing where there are none.
    fn list(self: &Rc<Self>) {
        while let Some(child) = self.remembered.first_child() {
            self.remembered.remove(&child);
        }
        let (any, kept, long, last_time, stops) = {
            let mut start = self.start.borrow_mut();
            (
                start.shows_a_list(),
                start.has_a_list(),
                start.is_long(),
                start.has_a_last_time(),
                start.may_stop_remembering(),
            )
        };
        if any {
            self.files(long);
        }
        let buttons = gtk4::Box::new(gtk4::Orientation::Vertical, ROOM / 4);
        buttons.set_margin_top(ROOM / 2);
        if last_time {
            let button = gtk4::Button::with_label(LAST_TIME);
            let me = Rc::clone(self);
            button.connect_clicked(move |_| {
                me.start.borrow_mut().open_last_time();
                me.shown.close();
            });
            buttons.append(&button);
        }
        if kept {
            let button = gtk4::Button::with_label(FORGET_ALL);
            button.add_css_class("flat");
            let me = Rc::clone(self);
            button.connect_clicked(move |_| {
                let every = me.start.borrow_mut().every_place();
                let said = me.start.borrow_mut().forget_all();
                crate::recent::forget(&every);
                me.say(&said);
                me.later_list();
            });
            buttons.append(&button);
        }
        if stops {
            let button = gtk4::Button::with_label(DO_NOT_REMEMBER);
            button.add_css_class("flat");
            let me = Rc::clone(self);
            button.connect_clicked(move |_| {
                let said = me.start.borrow_mut().do_not_remember();
                me.say(&said);
                me.later_list();
            });
            buttons.append(&button);
        }
        self.remembered.append(&buttons);
    }

    /// Puts the small pictures into their rooms, one a frame and from the second on: the window stands
    /// before the first is read.
    fn picture_the_rows(self: &Rc<Self>) {
        let stood = std::cell::Cell::new(false);
        let me = Rc::downgrade(self);
        self.remembered.add_tick_callback(move |_, _| {
            let Some(me) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if stood.replace(true) && !me.picture_one() {
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    /// The heading, the line to search in where the list is `long`, and the list.
    fn files(self: &Rc<Self>, long: bool) {
        let over = words(LAST_FILES);
        over.add_css_class("heading");
        over.set_margin_top(ROOM);
        self.remembered.append(&over);
        let list = gtk4::ListBox::new();
        list.set_selection_mode(gtk4::SelectionMode::None);
        list.add_css_class("rich-list");
        list.set_size_request(280, -1);
        list.update_property(&[gtk4::accessible::Property::Label(LAST_FILES)]);
        let none = words(NONE_FOUND);
        none.set_margin_top(ROOM / 4);
        none.set_margin_bottom(ROOM / 4);
        list.set_placeholder(Some(&none));
        self.fill(&list);
        let me = Rc::clone(self);
        list.connect_row_activated(move |_, row| {
            if let Ok(row) = usize::try_from(row.index()) {
                me.choose(row);
            }
        });
        if long {
            let search = gtk4::SearchEntry::new();
            search.set_placeholder_text(Some(SEARCH));
            search.update_property(&[gtk4::accessible::Property::Label(SEARCH)]);
            search.set_text(self.start.borrow().searched());
            let (me, listed) = (Rc::clone(self), list.clone());
            search.connect_search_changed(move |search| {
                me.start.borrow_mut().search(&search.text());
                me.fill(&listed);
            });
            search.connect_stop_search(|search| search.set_text(""));
            self.remembered.append(&search);
        }
        self.remembered.append(&list);
    }

    /// Puts into `list` the documents that are shown of it.
    fn fill(self: &Rc<Self>, list: &gtk4::ListBox) {
        while let Some(row) = list.row_at_index(0) {
            list.remove(&row);
        }
        self.rooms.borrow_mut().clear();
        let rows: Vec<(bool, [String; 2])> = self
            .start
            .borrow()
            .listed()
            .iter()
            .map(|row| (row.gone, lines(row)))
            .collect();
        for (index, (gone, [name, when])) in rows.into_iter().enumerate() {
            list.append(&self.row(index, gone, &name, &when));
        }
        self.rooms.borrow_mut().reverse();
        self.picture_the_rows();
    }

    fn row(self: &Rc<Self>, index: usize, gone: bool, name: &str, when: &str) -> gtk4::ListBoxRow {
        let across = gtk4::Box::new(gtk4::Orientation::Horizontal, ROOM / 4);
        let both = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        both.set_hexpand(true);
        let title = words(name);
        title.add_css_class("heading");
        let below = words(when);
        below.add_css_class("dim-label");
        both.append(&title);
        both.append(&below);
        if gone {
            title.add_css_class("dim-label");
            let look = gtk4::Button::with_label(LOOK_FOR_IT);
            look.set_halign(gtk4::Align::Start);
            look.update_property(&[gtk4::accessible::Property::Label(&format!(
                "{LOOK_FOR_IT} {name}"
            ))]);
            let me = Rc::clone(self);
            look.connect_clicked(move |_| me.look_for(index));
            both.append(&look);
        }
        let room = gtk4::Overlay::new();
        room.set_size_request(side(pictures::WIDE), side(pictures::HIGH));
        let page = gtk4::Image::builder()
            .icon_name("x-office-document-symbolic")
            .pixel_size(32)
            .hexpand(true)
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .css_classes(["dim-label"])
            .build();
        room.set_child(Some(&page));
        across.append(&room);
        self.rooms.borrow_mut().push((index, room));
        both.set_valign(gtk4::Align::Center);
        across.append(&both);
        let forget = gtk4::Button::from_icon_name("window-close-symbolic");
        forget.add_css_class("flat");
        forget.set_valign(gtk4::Align::Center);
        forget.set_tooltip_text(Some(FORGET_ONE));
        forget.update_property(&[gtk4::accessible::Property::Label(FORGET_ONE)]);
        let me = Rc::clone(self);
        forget.connect_clicked(move |_| {
            let path = me
                .start
                .borrow()
                .listed()
                .get(index)
                .map(|row| row.path.clone());
            let said = me.start.borrow_mut().forget(index);
            crate::recent::forget(path.as_slice());
            me.say(&said);
            me.later_list();
        });
        across.append(&forget);
        let row = gtk4::ListBoxRow::new();
        row.set_child(Some(&across));
        row.set_activatable(!gone);
        row.update_property(&[gtk4::accessible::Property::Label(&format!(
            "{name}. {when}"
        ))]);
        row
    }

    /// Puts the next small picture there is into its room. Whether a row was left to look at.
    fn picture_one(&self) -> bool {
        let Some((row, room)) = self.rooms.borrow_mut().pop() else {
            return false;
        };
        let Some(small) = self.start.borrow().picture(row) else {
            return true;
        };
        #[expect(clippy::cast_precision_loss, reason = "a hundred and a half")]
        let (wide, high) = (small.width as f32, small.height as f32);
        #[expect(clippy::cast_precision_loss, reason = "less than a hundred")]
        let zoom = (pictures::WIDE as f32 / wide).min(pictures::HIGH as f32 / high);
        let Some(shown) = crate::tree::as_large_as(&small, (wide * zoom, high * zoom)) else {
            return true;
        };
        // What the name beside it says already, for a person who does not see it.
        let picture = gtk4::Picture::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .paintable(&shown)
            .can_shrink(false)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        // Over the room and not in it: a picture asks for the width its shape has at the room's whole
        // height, and the name beside a lying page would begin further right than the others.
        room.set_child(gtk4::Widget::NONE);
        room.add_overlay(&picture);
        true
    }

    /// [`Self::list`], once the button that asked for it has had its press.
    fn later_list(self: &Rc<Self>) {
        let me = Rc::clone(self);
        glib::idle_add_local_once(move || me.list());
    }

    fn choose(self: &Rc<Self>, row: usize) {
        let there = self.start.borrow_mut().choose(row);
        if there {
            self.shown.close();
        } else {
            self.later_list();
        }
    }

    fn choose_a_file(self: &Rc<Self>) {
        self.asks_for_a_file(&gtk4::FileDialog::new(), |me, path| me.opens(path));
    }

    /// *Look for It…*: what is found is opened, and is known again by its sum.
    fn look_for(self: &Rc<Self>, row: usize) {
        let Some(sought) = self.start.borrow().sought(row) else {
            self.later_list();
            return;
        };
        let dialog = gtk4::FileDialog::new();
        dialog.set_title(&sought.title);
        dialog.set_initial_folder(Some(&gio::File::for_path(&sought.folder)));
        self.asks_for_a_file(&dialog, |me, path| me.opens(path));
    }

    fn asks_for_a_file(
        self: &Rc<Self>,
        dialog: &gtk4::FileDialog,
        takes: impl FnOnce(&Rc<Self>, PathBuf) + 'static,
    ) {
        dialog.set_modal(true);
        let me = Rc::clone(self);
        dialog.open(Some(&self.shown), gio::Cancellable::NONE, move |chosen| {
            match crate::controls::chooser_answered(chosen) {
                Ok(Some(path)) => takes(&me, path),
                Ok(None) => {}
                Err(said) => me.say(&said),
            }
        });
    }

    fn opens(&self, path: PathBuf) {
        self.start.borrow_mut().open(path);
        self.shown.close();
    }

    fn say(&self, what: &str) {
        self.says.set_text(what);
        self.says.set_visible(!what.is_empty());
    }
}

/// A side of a small picture's room as GTK states one.
fn side(length: u32) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// Words on lines of their own, as wide as the column.
fn words(said: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(said));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_max_width_chars(COLUMN / 8);
    label
}
