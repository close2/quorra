//! The list of every comment, drawn with GTK's controls (ADR 11378).
//!
//! What it holds, finds and does is [`viewer_host::comment_list`]'s; here are the widgets. The rows are a
//! `GtkListView` over the entries themselves, so that a document of many thousand comments costs the
//! rows on the screen.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, pango};
use pdf_syntax::ObjectId;
use viewer_host::comment_list::{self, Act, Entry, LOOK, Row, ShownAct, in_a_window};
use viewer_host::panel::Tab;

use super::{Host, with};

/// The width of the strip in a comment's colour.
const STRIP: i32 = 5;

/// What the rows on the screen share: the acts of the one chosen comment, which stand in its row.
#[derive(Debug, Default)]
struct Shared {
    one: Option<ObjectId>,
    acts: Vec<ShownAct>,
    rows: Vec<RowWidgets>,
}

/// One row's widgets, given another comment as the list is scrolled.
#[derive(Debug, Clone)]
struct RowWidgets {
    item: glib::WeakRef<gtk4::ListItem>,
    around: gtk4::Box,
    heading: gtk4::Label,
    comment: gtk4::Box,
    strip: gtk4::DrawingArea,
    colour: Rc<Cell<Option<[u8; 3]>>>,
    head: gtk4::Label,
    words: gtk4::Label,
    marked: gtk4::Label,
    said: gtk4::Label,
    acts: gtk4::Box,
}

/// The panel.
#[derive(Debug)]
pub(super) struct CommentsPanel {
    search: gtk4::SearchEntry,
    offers: gtk4::Box,
    offered: Vec<comment_list::Offer>,
    pin: gtk4::ToggleButton,
    pale: gtk4::CheckButton,
    status: gtk4::Label,
    several: gtk4::FlowBox,
    severals: Vec<ShownAct>,
    model: gio::ListStore,
    selection: gtk4::MultiSelection,
    list: gtk4::ListView,
    scroller: gtk4::ScrolledWindow,
    shared: Rc<RefCell<Shared>>,
    /// The window is changing its own controls, which is nobody's doing.
    quiet: Rc<Cell<bool>>,
}

/// How many frames a row may take to come onto the screen before it is given up on.
const FRAMES_FOR_A_ROW: u8 = 10;

/// Something done to the list by a person, once GTK is through with the event.
pub(super) fn later(me: &Weak<RefCell<Host>>, done: impl FnOnce(&mut Host) + 'static) {
    let me = me.clone();
    glib::idle_add_local_once(move || with(&me, done));
}

/// A label that wraps and begins at the start of its line.
pub(super) fn line(class: Option<&str>) -> gtk4::Label {
    let label = gtk4::Label::new(None);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_xalign(0.0);
    label.set_natural_wrap_mode(gtk4::NaturalWrapMode::None);
    if let Some(class) = class {
        label.add_css_class(class);
    }
    label
}

/// Shows `text` in `label`, which goes where there is none.
pub(super) fn say(label: &gtk4::Label, text: &str) {
    label.set_text(text);
    label.set_visible(!text.is_empty());
}

impl RowWidgets {
    fn new(item: &gtk4::ListItem) -> Self {
        let colour = Rc::new(Cell::new(None));
        let strip = gtk4::DrawingArea::new();
        strip.set_content_width(STRIP);
        strip.set_draw_func({
            let colour: Rc<Cell<Option<[u8; 3]>>> = Rc::clone(&colour);
            move |_, cr, width, height| {
                let Some([red, green, blue]) = colour.get() else {
                    return;
                };
                let part = |of: u8| f64::from(of) / 255.0;
                cr.set_source_rgb(part(red), part(green), part(blue));
                cr.rectangle(0.0, 0.0, f64::from(width), f64::from(height));
                if let Err(error) = cr.fill() {
                    viewer_host::say!("note: a comment's colour could not be drawn: {error}");
                }
            }
        });
        let texts = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        texts.set_hexpand(true);
        let head = line(Some("caption-heading"));
        let words = line(None);
        let marked = line(Some("dim-label"));
        marked.set_lines(2);
        marked.set_ellipsize(pango::EllipsizeMode::End);
        let said = line(Some("caption"));
        let acts = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
        for part in [&head, &words, &marked, &said] {
            texts.append(part);
        }
        texts.append(&acts);
        let comment = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        comment.set_margin_top(4);
        comment.set_margin_bottom(4);
        comment.append(&strip);
        comment.append(&texts);
        let heading = line(Some("heading"));
        heading.set_margin_top(8);
        let around = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .accessible_role(gtk4::AccessibleRole::Group)
            .build();
        around.append(&heading);
        around.append(&comment);
        Self {
            item: item.downgrade(),
            around,
            heading,
            comment,
            strip,
            colour,
            head,
            words,
            marked,
            said,
            acts,
        }
    }

    /// The row the item now has.
    fn row(&self) -> Option<Row> {
        let held = self.item.upgrade()?.item()?;
        let held = held.downcast::<glib::BoxedAnyObject>().ok()?;
        Some(held.borrow::<Row>().clone())
    }

    fn fill(&self) {
        let (Some(item), Some(row)) = (self.item.upgrade(), self.row()) else {
            return;
        };
        let entry = match &row {
            Row::Heading(page) => {
                say(&self.heading, page);
                self.speak(page);
                None
            }
            Row::Comment(entry) => Some(entry),
        };
        // A page's name is passed over by the keyboard and chosen by nobody.
        item.set_selectable(entry.is_some());
        item.set_activatable(entry.is_some());
        self.heading.set_visible(entry.is_none());
        self.comment.set_visible(entry.is_some());
        if let Some(entry) = entry {
            self.fill_with(entry);
            self.speak(&entry.spoken);
        }
    }

    /// The whole row in one name, which GTK's item takes from what stands in it.
    fn speak(&self, name: &str) {
        self.around
            .update_property(&[gtk4::accessible::Property::Label(name)]);
    }

    fn fill_with(&self, entry: &Entry) {
        self.colour.set(entry.colour);
        self.strip.queue_draw();
        say(&self.head, &entry.head);
        say(&self.words, &entry.words);
        say(&self.marked, &entry.marked);
        say(&self.said, &entry.said_of_it());
    }

    /// The acts, in the row of the one chosen comment and in no other.
    fn show_acts(&self, shared: &Shared, me: &Weak<RefCell<Host>>) {
        empty(&self.acts);
        let ours = match self.row() {
            Some(Row::Comment(entry)) => shared.one == Some(entry.annotation),
            _ => false,
        };
        self.acts.set_visible(ours);
        if ours {
            for act in &shared.acts {
                self.acts.append(&act_button(*act, me));
            }
        }
    }
}

fn empty(of: &gtk4::Box) {
    while let Some(child) = of.first_child() {
        of.remove(&child);
    }
}

/// The button of one act.
fn act_button(shown: ShownAct, me: &Weak<RefCell<Host>>) -> gtk4::Widget {
    let act = shown.act;
    let me = me.clone();
    let press = move || later(&me, move |host| host.act_on_the_comments(act));
    let button: gtk4::Widget = if let Some(on) = shown.on {
        let tick = gtk4::CheckButton::with_label(act.label());
        tick.set_active(on);
        tick.connect_toggled(move |_| press());
        tick.upcast()
    } else if let Act::Colour(swatch) = act {
        let area = gtk4::DrawingArea::new();
        area.set_content_width(16);
        area.set_content_height(16);
        area.set_draw_func(move |_, cr, width, height| {
            let [red, green, blue] = swatch.colour().map(f64::from);
            cr.set_source_rgb(red, green, blue);
            cr.rectangle(0.0, 0.0, f64::from(width), f64::from(height));
            if let Err(error) = cr.fill() {
                viewer_host::say!("note: a colour could not be drawn: {error}");
            }
        });
        let button = gtk4::Button::new();
        button.set_child(Some(&area));
        button.add_css_class("flat");
        button.update_property(&[gtk4::accessible::Property::Label(act.label())]);
        button.connect_clicked(move |_| press());
        button.upcast()
    } else {
        let button = gtk4::Button::with_label(act.label());
        button.add_css_class("flat");
        button.connect_clicked(move |_| press());
        button.upcast()
    };
    button.add_css_class("quorra-act");
    button.set_tooltip_text(Some(shown.dimmed.unwrap_or(act.tip())));
    button.set_sensitive(shown.dimmed.is_none());
    button
}

/// The factory of the rows.
fn factory(shared: &Rc<RefCell<Shared>>, me: &Weak<RefCell<Host>>) -> gtk4::SignalListItemFactory {
    let factory = gtk4::SignalListItemFactory::new();
    let of = |item: &glib::Object| item.downcast_ref::<gtk4::ListItem>().cloned();
    factory.connect_setup({
        let shared = Rc::clone(shared);
        move |_, item| {
            let Some(item) = of(item) else { return };
            let widgets = RowWidgets::new(&item);
            item.set_child(Some(&widgets.around));
            shared.borrow_mut().rows.push(widgets);
        }
    });
    factory.connect_teardown({
        let shared = Rc::clone(shared);
        move |_, item| {
            let Some(gone) = of(item) else { return };
            shared
                .borrow_mut()
                .rows
                .retain(|row| row.item.upgrade().is_some_and(|item| item != gone));
        }
    });
    let me = me.clone();
    let shared = Rc::clone(shared);
    factory.connect_bind(move |_, item| {
        let Some(item) = of(item) else { return };
        let shared = shared.borrow();
        if let Some(row) = shared
            .rows
            .iter()
            .find(|row| row.item.upgrade().as_ref() == Some(&item))
        {
            row.fill();
            row.show_acts(&shared, &me);
        }
    });
    factory
}

impl CommentsPanel {
    fn new(me: &Weak<RefCell<Host>>, into: &gtk4::Box) -> Self {
        let quiet = Rc::new(Cell::new(false));
        let shared = Rc::new(RefCell::new(Shared::default()));
        let search = gtk4::SearchEntry::new();
        search.set_placeholder_text(Some(comment_list::SEARCH_HINT));
        search.update_property(&[gtk4::accessible::Property::Label("Search comments")]);
        let offers = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let pin = gtk4::ToggleButton::with_label(comment_list::PIN);
        pin.set_tooltip_text(Some(comment_list::PIN_TIP));
        let pale = gtk4::CheckButton::with_label(comment_list::PALE);
        pale.set_tooltip_text(Some(comment_list::PALE_TIP));
        pale.set_hexpand(true);
        let switches = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        switches.append(&pale);
        switches.append(&pin);
        let status = line(Some("dim-label"));
        // More acts than a narrow panel has room for in one line go on in a second.
        let several = gtk4::FlowBox::builder()
            .selection_mode(gtk4::SelectionMode::None)
            .max_children_per_line(10)
            .build();

        let model = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk4::MultiSelection::new(Some(model.clone()));
        let list = gtk4::ListView::new(Some(selection.clone()), Some(factory(&shared, me)));
        list.update_property(&[gtk4::accessible::Property::Label("Comments")]);
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_vexpand(true);
        scroller.set_hscrollbar_policy(gtk4::PolicyType::Never);
        scroller.set_child(Some(&list));

        for (margin, part) in [
            (6, search.upcast_ref::<gtk4::Widget>()),
            (6, offers.upcast_ref()),
            (6, switches.upcast_ref()),
            (6, status.upcast_ref()),
            (6, several.upcast_ref()),
            (0, scroller.upcast_ref()),
        ] {
            part.set_margin_start(margin);
            part.set_margin_end(margin);
            part.set_margin_top(margin / 2);
            into.append(part);
        }
        let panel = Self {
            search,
            offers,
            offered: Vec::new(),
            pin,
            pale,
            status,
            several,
            severals: Vec::new(),
            model,
            selection,
            list,
            scroller,
            shared,
            quiet,
        };
        panel.listen(me);
        panel
    }

    /// What a person does to it reaches the host.
    fn listen(&self, me: &Weak<RefCell<Host>>) {
        let to = me.clone();
        self.search.connect_changed(move |entry| {
            let text = entry.text().to_string();
            later(&to, move |host| {
                in_a_window::seek(host, &text);
                host.show_the_comments();
            });
        });
        // Down goes from the line into the list, and Escape empties the line before it leaves it.
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let to = me.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if !matches!(key, gdk::Key::Down | gdk::Key::KP_Down) {
                return glib::Propagation::Proceed;
            }
            later(&to, |host| host.step_in_the_comments(0, false));
            glib::Propagation::Stop
        });
        self.search.add_controller(keys);
        let to = me.clone();
        self.search.connect_stop_search(move |entry| {
            if entry.text().is_empty() {
                later(&to, |host| {
                    host.ui.page_area.grab_focus();
                });
            } else {
                entry.set_text("");
            }
        });
        let (to, quiet) = (me.clone(), Rc::clone(&self.quiet));
        self.pin.connect_toggled(move |pin| {
            let on = pin.is_active();
            if !quiet.get() {
                later(&to, move |host| {
                    host.state.showing.comments.pin(on);
                    host.show_the_comments();
                });
            }
        });
        let to = me.clone();
        self.pale.connect_toggled(move |pale| {
            let on = pale.is_active();
            later(&to, move |host| in_a_window::switch_pale(host, on));
        });
        let (to, quiet) = (me.clone(), Rc::clone(&self.quiet));
        self.selection.connect_selection_changed(move |_, _, _| {
            if !quiet.get() {
                later(&to, Host::the_comments_are_chosen);
            }
        });
        let to = me.clone();
        self.list
            .connect_activate(move |_, _| later(&to, Host::open_the_comment));
        self.listen_for_scrolling(me);
        self.listen_for_keys(me);
    }

    /// A wheel over the list or a press on its scroll bar holds it still.
    fn listen_for_scrolling(&self, me: &Weak<RefCell<Host>>) {
        let holds = |me: &Weak<RefCell<Host>>| {
            later(me, |host| {
                if !host.state.showing.comments.is_pinned() {
                    host.state.showing.comments.pin(true);
                    host.show_the_comments();
                }
            });
        };
        let wheel = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        wheel.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let to = me.clone();
        wheel.connect_scroll(move |_, _, _| {
            holds(&to);
            glib::Propagation::Proceed
        });
        self.scroller.add_controller(wheel);
        let press = gtk4::GestureClick::new();
        press.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let to = me.clone();
        press.connect_pressed(move |_, _, _, _| holds(&to));
        self.scroller.vscrollbar().add_controller(press);
    }

    /// The arrows go from comment to comment over the names of the pages; Space ticks, Delete takes
    /// away. Enter is GTK's own activation of the row.
    fn listen_for_keys(&self, me: &Weak<RefCell<Host>>) {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let to = me.clone();
        let list = self.list.downgrade();
        keys.connect_key_pressed(move |_, key, _, held| {
            // A button in a row keeps its own keys.
            let in_a_row = list.upgrade().is_some_and(|list| {
                list.root()
                    .and_then(|root| root.focus())
                    .is_some_and(|focus| focus.parent().as_ref() == Some(list.upcast_ref()))
            });
            let by = match key {
                gdk::Key::Down | gdk::Key::KP_Down => 1,
                gdk::Key::Up | gdk::Key::KP_Up => -1,
                gdk::Key::Page_Down => 8,
                gdk::Key::Page_Up => -8,
                gdk::Key::Home => isize::MIN,
                gdk::Key::End => isize::MAX,
                gdk::Key::space if in_a_row => {
                    later(&to, |host| host.act_on_the_comments(Act::Done));
                    return glib::Propagation::Stop;
                }
                gdk::Key::Delete if in_a_row => {
                    later(&to, |host| host.act_on_the_comments(Act::Delete));
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            };
            let extends = held.contains(gdk::ModifierType::SHIFT_MASK);
            later(&to, move |host| host.step_in_the_comments(by, extends));
            glib::Propagation::Stop
        });
        self.list.add_controller(keys);
    }

    /// The rows chosen, and the one the keyboard is on.
    fn chosen(&self) -> Vec<usize> {
        let set = self.selection.selection();
        (0..set.size())
            .filter_map(|nth| u32::try_from(nth).ok())
            .filter_map(|nth| usize::try_from(set.nth(nth)).ok())
            .collect()
    }

    /// The widget of row `at`, where it is on the screen.
    fn widget_of(&self, at: usize) -> Option<gtk4::Widget> {
        let at = u32::try_from(at).ok()?;
        self.shared
            .borrow()
            .rows
            .iter()
            .find(|row| {
                row.around.is_mapped()
                    && row.item.upgrade().is_some_and(|item| item.position() == at)
            })
            .and_then(|row| row.around.parent())
    }

    /// Row `at` in sight; at the top where `top`, and with the keyboard on it where `keyboard`.
    fn bring(&self, at: usize, top: bool, keyboard: bool) {
        let shared = Rc::clone(&self.shared);
        bring(&self.list, at, top, keyboard, move |place| {
            shared
                .borrow()
                .rows
                .iter()
                .find(|row| {
                    row.item
                        .upgrade()
                        .is_some_and(|item| item.position() == place)
                })
                .and_then(|row| row.around.parent())
        });
    }
}

impl Host {
    /// The panel made new for the document in front, empty: it is filled while it is seen.
    pub(super) fn put_up_the_comments(&mut self) {
        let Some(slot) = self.ui.slots.get(Tab::Comments.index()) else {
            return;
        };
        let panel = CommentsPanel::new(&self.me, slot);
        let list = &self.state.showing.comments;
        panel.quiet.set(true);
        panel.pin.set_active(list.is_pinned());
        panel.pale.set_active(list.pales());
        panel.search.set_text(list.text());
        panel.quiet.set(false);
        self.comments = Some(panel);
        // What this document's list already holds goes into the new one as one change.
        self.state.showing.comments.take_changes();
        let rows = self.state.showing.comments.rows().len();
        self.splice_the_comments(comment_list::Change {
            at: 0,
            removed: 0,
            added: rows,
        });
        self.show_the_comments();
    }

    /// The keyboard to the search, whose arrow down goes on into the list.
    pub(super) fn give_the_comments_the_keyboard(&self) {
        if let Some(panel) = &self.comments {
            panel.search.grab_focus();
        }
    }

    fn the_comments_are_seen(&self) -> bool {
        self.ui
            .slots
            .get(Tab::Comments.index())
            .is_some_and(WidgetExt::is_mapped)
    }

    /// A look at the list once the window has run dry, where it is seen.
    pub(super) fn look_at_the_comments_soon(&mut self) {
        if self.the_comments_are_seen() && !self.comments_armed {
            self.comments_armed = true;
            later(&self.me, Self::look_at_the_comments);
        }
    }

    fn look_at_the_comments(&mut self) {
        self.comments_armed = false;
        if !self.the_comments_are_seen() {
            self.state.showing.comments.leave();
            return;
        }
        if in_a_window::attend(self) {
            self.show_the_comments();
            self.refresh_chrome();
        }
        if self.state.showing.comments.wants_a_look() && !self.comments_armed {
            self.comments_armed = true;
            let me = self.me.clone();
            glib::timeout_add_local_once(LOOK, move || with(&me, Self::look_at_the_comments));
        }
    }

    fn splice_the_comments(&self, change: comment_list::Change) {
        let Some(panel) = &self.comments else {
            return;
        };
        let rows: Vec<glib::BoxedAnyObject> = (change.at..change.at.saturating_add(change.added))
            .filter_map(|at| self.state.showing.comments.row(&self.state.viewer, at))
            .map(glib::BoxedAnyObject::new)
            .collect();
        let narrow = |of: usize| u32::try_from(of).unwrap_or(u32::MAX);
        panel
            .model
            .splice(narrow(change.at), narrow(change.removed), &rows);
    }

    /// The widgets as the list stands now.
    fn show_the_comments(&mut self) {
        let changes = self.state.showing.comments.take_changes();
        let top = self.state.showing.comments.take_top();
        let Some(panel) = &self.comments else {
            return;
        };
        let keyboard = panel
            .list
            .state_flags()
            .contains(gtk4::StateFlags::FOCUS_WITHIN);
        panel.quiet.set(true);
        let merged = merged(&changes);
        if let Some((from, removed, added)) = merged {
            self.splice_the_comments(comment_list::Change {
                at: from,
                removed,
                added,
            });
        }
        let list = &self.state.showing.comments;
        let current = list.current();
        // What was read again is chosen as it was.
        let wanted = gtk4::Bitset::new_empty();
        if list.chosen() > 0 {
            for at in (0..list.rows().len()).filter(|&at| list.is_chosen(at)) {
                wanted.add(u32::try_from(at).unwrap_or(u32::MAX));
            }
        }
        if !panel.selection.selection().equals(&wanted) {
            panel
                .selection
                .set_selection(&wanted, &gtk4::Bitset::new_range(0, panel.model.n_items()));
        }
        panel.pin.set_active(list.is_pinned());
        panel.quiet.set(false);
        if let Some(top) = top {
            panel.bring(top, true, false);
        }
        if keyboard
            && let Some(at) = current
            // GTK gives the keyboard of a row taken away to a row beside it.
            && (merged.is_some() || !focus_is_in_a_row(&panel.list))
            && !panel.widget_of(at).is_some_and(|row| holds_the_focus(&row))
        {
            panel.bring(at, false, true);
        }
        say(&panel.status, &list.status());
        super::panels::dim_the_empty(
            &self.ui.tabs,
            &self.ui.slots[Tab::Comments.index()],
            list.is_empty()
                .filter(|empty| *empty)
                .and_then(|_| Tab::Comments.nothing()),
        );
        self.show_the_offers();
        self.show_the_acts();
    }

    /// The ways to go on, while the line has the keyboard.
    fn show_the_offers(&mut self) {
        let list = &self.state.showing.comments;
        let Some(panel) = &mut self.comments else {
            return;
        };
        let typing = panel
            .search
            .state_flags()
            .contains(gtk4::StateFlags::FOCUS_WITHIN);
        let offered = if typing && !list.text().is_empty() {
            list.offers()
        } else {
            Vec::new()
        };
        if offered == panel.offered {
            return;
        }
        empty(&panel.offers);
        for offer in &offered {
            let button = gtk4::Button::with_label(&offer.label);
            button.add_css_class("flat");
            if let Some(label) = button.child().and_downcast::<gtk4::Label>() {
                label.set_xalign(0.0);
                label.set_ellipsize(pango::EllipsizeMode::End);
            }
            let (entry, text) = (panel.search.downgrade(), offer.text.clone());
            button.connect_clicked(move |_| {
                if let Some(entry) = entry.upgrade() {
                    entry.set_text(&text);
                    entry.grab_focus();
                    entry.set_position(-1);
                }
            });
            panel.offers.append(&button);
        }
        panel.offered = offered;
    }

    /// The acts of what is chosen: in its row for one comment, over the list for several.
    fn show_the_acts(&mut self) {
        let reader = self.state.preferences.author_text();
        let list = &self.state.showing.comments;
        let acts = list.acts(&self.state.viewer, &reader);
        let many = list.chosen();
        let one = list
            .current()
            .filter(|_| many == 1)
            .and_then(|at| list.entry(at))
            .map(|entry| entry.annotation);
        let Some(panel) = &mut self.comments else {
            return;
        };
        let (in_the_row, over) = if many > 1 {
            (Vec::new(), acts)
        } else {
            (acts, Vec::new())
        };
        if panel.severals != over {
            while let Some(cell) = panel.several.first_child() {
                panel.several.remove(&cell);
            }
            for act in &over {
                panel.several.insert(&act_button(*act, &self.me), -1);
                // The button takes the keyboard, not the cell it is in.
                if let Some(cell) = panel.several.last_child() {
                    cell.set_focusable(false);
                }
            }
            panel.severals = over;
        }
        let mut shared = panel.shared.borrow_mut();
        if shared.one != one || shared.acts != in_the_row {
            shared.one = one;
            shared.acts = in_the_row;
            for row in &shared.rows {
                row.show_acts(&shared, &self.me);
            }
        }
    }

    fn the_comments_are_chosen(&mut self) {
        let Some(panel) = &self.comments else {
            return;
        };
        let rows = panel.chosen();
        let current = match rows.as_slice() {
            [one] => Some(*one),
            _ => self.state.showing.comments.current(),
        };
        in_a_window::choose(self, &rows, current);
        self.show_the_comments();
        self.look_at_the_comments_soon();
    }

    /// The keyboard goes `by` comments on, and chooses all between where it `extends`.
    fn step_in_the_comments(&mut self, by: isize, extends: bool) {
        let list = &mut self.state.showing.comments;
        let Some(at) = list.stepped(by) else {
            return;
        };
        if let Some(command) = list.press(at, extends, false) {
            self.dispatch(command);
        }
        if let Some(panel) = &self.comments {
            panel.bring(at, false, true);
        }
        self.show_the_comments();
        self.look_at_the_comments_soon();
    }

    fn act_on_the_comments(&mut self, act: Act) {
        in_a_window::act(self, act);
        self.mind_the_popups();
        self.refresh_chrome();
        self.look_at_the_comments_soon();
    }

    fn open_the_comment(&mut self) {
        in_a_window::open(self);
        self.mind_the_popups();
        self.refresh_chrome();
    }
}

/// Row `at` of `list` in sight; at the top where `top`, and with the keyboard on it where `keyboard`.
/// `row_of` has the widget of a row, where it has one.
pub(super) fn bring(
    list: &gtk4::ListView,
    at: usize,
    top: bool,
    keyboard: bool,
    row_of: impl Fn(u32) -> Option<gtk4::Widget> + 'static,
) {
    let Ok(place) = u32::try_from(at) else {
        return;
    };
    if let Err(error) = list.activate_action("list.scroll-to-item", Some(&place.to_variant())) {
        viewer_host::say!("note: a list cannot be scrolled: {error}");
    }
    // GTK brings a row into sight at the nearer end, and lays it out only then. A row just made is on
    // the screen, and can have the keyboard, a frame or two later.
    let frames = Cell::new(0_u8);
    list.add_tick_callback(move |list, _| {
        frames.set(frames.get().saturating_add(1));
        let row = row_of(place);
        if row.as_ref().is_none_or(|row| !row.is_mapped()) && frames.get() < FRAMES_FOR_A_ROW {
            return glib::ControlFlow::Continue;
        }
        if let Some(row) = row {
            if top
                && let Some(bounds) = row.compute_bounds(list)
                && let Some(to) = list.vadjustment()
            {
                to.set_value(to.value() + f64::from(bounds.y()));
            }
            if keyboard {
                row.grab_focus();
            }
        }
        glib::ControlFlow::Break
    });
}

/// Whether the keyboard is on a row or on a button of one.
pub(super) fn focus_is_in_a_row(list: &gtk4::ListView) -> bool {
    list.root()
        .and_then(|root| root.focus())
        .is_some_and(|focus| &focus != list.upcast_ref::<gtk4::Widget>() && focus.is_ancestor(list))
}

/// Whether the keyboard is on `widget` or in it.
pub(super) fn holds_the_focus(widget: &gtk4::Widget) -> bool {
    widget
        .state_flags()
        .contains(gtk4::StateFlags::FOCUS_WITHIN)
}

/// Several changes as one: from the first row any of them touches to the last.
pub(super) fn merged(changes: &[comment_list::Change]) -> Option<(usize, usize, usize)> {
    let mut all: Option<(usize, usize, usize)> = None;
    for change in changes {
        all = Some(match all {
            None => (change.at, change.removed, change.added),
            Some((at, removed, added)) => {
                let from = at.min(change.at);
                // The end of what differs so far, in the rows before this change.
                let end = at
                    .saturating_add(added)
                    .max(change.at.saturating_add(change.removed));
                let before = end.saturating_sub(at.saturating_add(added));
                (
                    from,
                    at.saturating_sub(from)
                        .saturating_add(removed)
                        .saturating_add(before),
                    end.saturating_sub(from)
                        .saturating_sub(change.removed)
                        .saturating_add(change.added),
                )
            }
        });
    }
    all
}

/// Reads while the list is on the screen, and stops as a person turns away from it.
pub(super) fn read_while_seen(slots: &[gtk4::Box], me: &Weak<RefCell<Host>>) {
    let Some(slot) = slots.get(Tab::Comments.index()) else {
        return;
    };
    let to = me.clone();
    slot.connect_map(move |_| later(&to, Host::look_at_the_comments_soon));
    let to = me.clone();
    slot.connect_unmap(move |_| later(&to, Host::look_at_the_comments));
}

#[cfg(test)]
mod tests {
    use super::{comment_list::Change, merged};

    #[test]
    fn several_changes_come_to_the_same_list_as_one() {
        let changes = [(5, 2, 4), (0, 0, 3), (11, 1, 0), (2, 6, 2)];
        let mut one_by_one: Vec<u32> = (0..20).collect();
        let mut fresh = 100;
        let mut told = Vec::new();
        for (at, removed, added) in changes {
            let new: Vec<u32> = (fresh..fresh + u32::try_from(added).expect("small")).collect();
            fresh += 10;
            one_by_one.splice(at..at + removed, new);
            told.push(Change { at, removed, added });
        }
        let (at, removed, added) = merged(&told).expect("there are some");
        let mut at_once: Vec<u32> = (0..20).collect();
        at_once.splice(at..at + removed, one_by_one[at..at + added].to_vec());
        assert_eq!(at_once, one_by_one);
    }
}
