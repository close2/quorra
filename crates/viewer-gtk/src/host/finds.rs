//! The number beside the words in the find bar, and the list of every find, drawn with GTK's controls
//! (ADR 11481).
//!
//! What it holds and says is [`viewer_host::find_list`]'s; here are the widgets. The rows are a
//! `GtkListView`, so that many thousand finds cost the rows on the screen.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use viewer_host::find_list::{LOOK, Row, in_a_window};
use viewer_host::panel::Tab;

use super::comments::{bring, focus_is_in_a_row, holds_the_focus, later, line, merged, say};
use super::{Host, with};

/// One row's words, given another find as the list is scrolled.
type RowWords = (glib::WeakRef<gtk4::ListItem>, gtk4::Label);

/// The panel.
#[derive(Debug)]
pub(super) struct FindsPanel {
    status: gtk4::Label,
    model: gio::ListStore,
    selection: gtk4::SingleSelection,
    list: gtk4::ListView,
    last_line: gtk4::Label,
    rows: Rc<RefCell<Vec<RowWords>>>,
    /// How many rows were brought into sight: a row still on its way gives up for a later one.
    brought: Rc<Cell<u64>>,
    /// The window is changing its own controls, which is nobody's doing.
    quiet: Rc<Cell<bool>>,
}

/// `row` in the item's label: a page's name, or a find in bold and underlined among its words.
fn fill(item: &gtk4::ListItem, label: &gtk4::Label) {
    let Some(held) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
        return;
    };
    let row = held.borrow::<Row>();
    let find = matches!(&*row, Row::Find(_));
    // A page's name is passed over by the keyboard and chosen by nobody.
    item.set_selectable(find);
    item.set_activatable(find);
    let spoken = match &*row {
        Row::Heading(page) => {
            label.set_text(page);
            label.add_css_class("heading");
            page
        }
        Row::Find(shown) => {
            let plain = glib::markup_escape_text;
            label.remove_css_class("heading");
            label.set_markup(&format!(
                "{}<b><u>{}</u></b>{}",
                plain(&shown.before),
                plain(&shown.found),
                plain(&shown.after)
            ));
            &shown.spoken
        }
    };
    label.update_property(&[gtk4::accessible::Property::Label(spoken)]);
}

fn factory(rows: &Rc<RefCell<Vec<RowWords>>>) -> gtk4::SignalListItemFactory {
    let factory = gtk4::SignalListItemFactory::new();
    let of = |item: &glib::Object| item.downcast_ref::<gtk4::ListItem>().cloned();
    factory.connect_setup({
        let rows = Rc::clone(rows);
        move |_, item| {
            let Some(item) = of(item) else { return };
            let label = line(None);
            label.set_margin_top(4);
            label.set_margin_bottom(4);
            item.set_child(Some(&label));
            rows.borrow_mut().push((item.downgrade(), label));
        }
    });
    factory.connect_teardown({
        let rows = Rc::clone(rows);
        move |_, item| {
            let Some(gone) = of(item) else { return };
            rows.borrow_mut()
                .retain(|(item, _)| item.upgrade().is_some_and(|item| item != gone));
        }
    });
    factory.connect_bind(move |_, item| {
        let Some(item) = of(item) else { return };
        if let Some(label) = item.child().and_downcast::<gtk4::Label>() {
            fill(&item, &label);
        }
    });
    factory
}

impl FindsPanel {
    fn new(me: &Weak<RefCell<Host>>, into: &gtk4::Box) -> Self {
        let rows = Rc::default();
        let status = line(Some("dim-label"));
        let last_line = line(Some("caption"));
        let model = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk4::SingleSelection::builder()
            .model(&model)
            .autoselect(false)
            .can_unselect(true)
            .build();
        let list = gtk4::ListView::new(Some(selection.clone()), Some(factory(&rows)));
        list.update_property(&[gtk4::accessible::Property::Label("Finds")]);
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_vexpand(true);
        scroller.set_hscrollbar_policy(gtk4::PolicyType::Never);
        scroller.set_child(Some(&list));
        for (margin, part) in [
            (6, status.upcast_ref::<gtk4::Widget>()),
            (0, scroller.upcast_ref()),
            (6, last_line.upcast_ref()),
        ] {
            part.set_margin_start(margin);
            part.set_margin_end(margin);
            part.set_margin_top(margin / 2);
            part.set_margin_bottom(margin / 2);
            into.append(part);
        }
        let panel = Self {
            status,
            model,
            selection,
            list,
            last_line,
            rows,
            brought: Rc::default(),
            quiet: Rc::new(Cell::new(false)),
        };
        panel.listen(me);
        panel
    }

    fn listen(&self, me: &Weak<RefCell<Host>>) {
        let (to, quiet) = (me.clone(), Rc::clone(&self.quiet));
        self.selection.connect_selected_notify(move |selection| {
            let at = usize::try_from(selection.selected()).unwrap_or(usize::MAX);
            if !quiet.get() {
                later(&to, move |host| host.choose_a_find(at));
            }
        });
        // Enter goes to the find as an arrow does, and the keyboard goes with it.
        let to = me.clone();
        self.list.connect_activate(move |_, at| {
            let at = usize::try_from(at).unwrap_or(usize::MAX);
            later(&to, move |host| {
                host.choose_a_find(at);
                host.ui.page_area.grab_focus();
            });
        });
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let to = me.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            let by = match key {
                gdk::Key::Down | gdk::Key::KP_Down => 1,
                gdk::Key::Up | gdk::Key::KP_Up => -1,
                gdk::Key::Page_Down => 8,
                gdk::Key::Page_Up => -8,
                gdk::Key::Home => isize::MIN,
                gdk::Key::End => isize::MAX,
                _ => return glib::Propagation::Proceed,
            };
            later(&to, move |host| host.step_in_the_finds(by));
            glib::Propagation::Stop
        });
        self.list.add_controller(keys);
    }

    /// Whether row `at` is the chosen one and has the keyboard.
    #[cfg(test)]
    pub(super) fn has_the_keyboard_on(&self, at: u32) -> bool {
        let rows = self.rows.borrow();
        self.selection.selected() == at
            && rows
                .iter()
                .filter(|(item, _)| item.upgrade().is_some_and(|item| item.position() == at))
                .filter_map(|(_, label)| label.parent())
                .any(|row| holds_the_focus(&row))
    }

    fn bring(&self, at: usize, keyboard: bool) {
        let rows = Rc::clone(&self.rows);
        let brought = Rc::clone(&self.brought);
        let ours = brought.get().wrapping_add(1);
        brought.set(ours);
        bring(&self.list, at, false, keyboard, move |place| {
            if brought.get() != ours {
                return None;
            }
            rows.borrow()
                .iter()
                .find(|(item, _)| item.upgrade().is_some_and(|item| item.position() == place))
                .and_then(|(_, label)| label.parent())
        });
    }
}

impl Host {
    /// The panel made new for the document in front.
    pub(super) fn put_up_the_finds(&mut self) {
        let Some(slot) = self.ui.slots.get(Tab::Finds.index()) else {
            return;
        };
        self.finds = Some(FindsPanel::new(&self.me, slot));
        // What this document's list already holds goes into the new one as one change.
        self.state.showing.finds.take_changes();
        self.splice_the_finds(0, 0, self.state.showing.finds.rows().len());
        self.show_the_finds();
    }

    fn the_finds_are_seen(&self) -> bool {
        self.ui
            .slots
            .get(Tab::Finds.index())
            .is_some_and(WidgetExt::is_mapped)
    }

    /// A look at the finds once the window has run dry, where something is looked for.
    pub(super) fn look_at_the_finds_soon(&mut self) {
        let looked_for =
            !self.state.needle.is_empty() || !self.ui.find_beside.count.text().is_empty();
        if looked_for && !self.finds_armed {
            self.finds_armed = true;
            later(&self.me, Self::look_at_the_finds);
        }
    }

    fn look_at_the_finds(&mut self) {
        self.finds_armed = false;
        if in_a_window::attend(self) {
            self.show_the_finds();
        }
        if self.state.showing.finds.wants_a_look() && !self.finds_armed {
            self.finds_armed = true;
            let me = self.me.clone();
            glib::timeout_add_local_once(LOOK, move || with(&me, Self::look_at_the_finds));
        }
    }

    fn splice_the_finds(&self, at: usize, removed: usize, added: usize) {
        let Some(panel) = &self.finds else {
            return;
        };
        let rows: Vec<glib::BoxedAnyObject> = (at..at.saturating_add(added))
            .filter_map(|at| self.state.showing.finds.row(&self.state.viewer, at))
            .map(glib::BoxedAnyObject::new)
            .collect();
        let narrow = |of: usize| u32::try_from(of).unwrap_or(u32::MAX);
        panel.quiet.set(true);
        panel.model.splice(narrow(at), narrow(removed), &rows);
        panel.quiet.set(false);
    }

    /// The number beside the words, and the list where a person sees it: rows nobody sees are not made.
    pub(super) fn show_the_finds(&mut self) {
        let count = &self.ui.find_beside.count;
        let said = self.state.showing.finds.beside_the_words();
        if count.text() != said {
            count.set_text(&said);
            count.set_tooltip_text(Some(&said));
        }
        let status = self.state.showing.finds.status();
        super::panels::dim_the_empty(
            &self.ui.tabs,
            &self.ui.slots[Tab::Finds.index()],
            (self.state.showing.finds.is_empty() == Some(true)).then_some(status.as_str()),
        );
        if !self.the_finds_are_seen() {
            return;
        }
        let changes = self.state.showing.finds.take_changes();
        let top = self.state.showing.finds.take_top();
        let Some(panel) = &self.finds else {
            return;
        };
        let keyboard = holds_the_focus(panel.list.upcast_ref());
        let merged = merged(&changes);
        if let Some((at, removed, added)) = merged {
            self.splice_the_finds(at, removed, added);
        }
        let list = &self.state.showing.finds;
        let current = list.current();
        let chosen = current
            .and_then(|at| u32::try_from(at).ok())
            .unwrap_or(gtk4::INVALID_LIST_POSITION);
        if panel.selection.selected() != chosen {
            panel.quiet.set(true);
            panel.selection.set_selected(chosen);
            panel.quiet.set(false);
        }
        if let Some(top) = top {
            panel.bring(top, false);
        }
        // GTK gives the keyboard of a row taken away to a row beside it.
        if keyboard
            && let Some(at) = current
            && (merged.is_some() || !focus_is_in_a_row(&panel.list))
        {
            panel.bring(at, true);
        }
        say(&panel.status, &status);
        say(&panel.last_line, &list.last_line(&self.state.viewer));
    }

    /// The keyboard to the list, on the find a person is on; to the words where nothing is looked for.
    pub(super) fn give_the_finds_the_keyboard(&mut self) {
        if self.state.needle.is_empty() {
            self.show_the_find_bar();
            return;
        }
        self.show_the_finds();
        let Some(panel) = &self.finds else {
            return;
        };
        match self.state.showing.finds.stepped(0) {
            Some(at) => panel.bring(at, true),
            None => {
                panel.list.grab_focus();
            }
        }
    }

    fn choose_a_find(&mut self, at: usize) {
        in_a_window::choose(self, at);
        self.show_the_finds();
    }

    pub(super) fn step_in_the_finds(&mut self, by: isize) {
        let Some(at) = in_a_window::step(self, by) else {
            return;
        };
        self.show_the_finds();
        if let Some(panel) = &self.finds {
            panel.bring(at, true);
        }
    }
}

/// The rows are made as a person turns to the list.
pub(super) fn fill_once_seen(slots: &[gtk4::Box], me: &Weak<RefCell<Host>>) {
    let Some(slot) = slots.get(Tab::Finds.index()) else {
        return;
    };
    let to = me.clone();
    slot.connect_map(move |_| later(&to, Host::show_the_finds));
}
