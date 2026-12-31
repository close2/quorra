//! [`PanelRow`]s in a real platform tree.
//!
//! `doc/todo/30`'s first item: "a platform tree view over `Query::Outline`, `Query::Layers` and
//! `Query::Attachments`, rather than `viewer_ui::chrome`'s own drawn sidebar. The chrome exists to
//! prove the queries answer enough; a native host is the proof they answer enough for somebody
//! else's widgets."
//!
//! The widgets are GTK4's modern list stack — [`gtk4::ListView`] over a
//! [`gtk4::TreeListModel`], with a [`gtk4::TreeExpander`] per row — rather than `GtkTreeView`,
//! which GTK deprecated in 4.10. That is not taste: this workspace turns warnings into errors in
//! CI, so a deprecated widget would not build.
//!
//! **Rows build their own widgets in `bind` rather than recycling ones built in `setup`.** The
//! recycling shape is what a list of a million rows needs, and it costs a signal handler whose
//! lifetime has to be managed by hand — the handler on a layer's switch must forget the row it
//! was bound to. An outline is tens to thousands of rows and only the *visible* ones are ever
//! bound, so the trade goes the other way here: fresh widgets, and a handler that cannot outlive
//! the row it names.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, pango};

use pdf_syntax::ObjectId;
use viewer_core::Moment;
use viewer_host::c_text;
use viewer_host::panel::{self, PanelRow, Picture, RowAction};
use viewer_host::past::{Change, Stands};
use viewer_host::step_pictures::{self, Small, StepPictures};

/// A file's own preview picture, where this host has decoded one.
///
/// §12.3.6's `FilmStrip`, `FreeForm` and `Linear` are built out of pictures of the *attachments*,
/// and this is how one reaches a row: the `/EmbeddedFiles` key in, the attachment's own first
/// page's §12.3.4 `/Thumb` out. No picture is most files and is not a defect (ADR 1251).
pub(crate) type Previews = Rc<dyn Fn(&str) -> Preview>;

/// What [`Previews`] answers for one file.
#[derive(Debug, Clone)]
pub(crate) enum Preview {
    /// The file's own picture, or `None` where it has none or never will.
    Drawn(Option<gdk::MemoryTexture>),
    /// The host is held by a command, or its viewer has not said yet, and can answer later, so the row
    /// is asked again (review 2393, H13).
    Busy,
}

/// The switches one tree shows, and the states they are to show.
///
/// A switch's widget is built when its row comes on to the screen, so the states are kept beside
/// the rows for the rows still to come, and the widgets on the screen are moved as they stand.
#[derive(Debug, Clone, Default)]
pub(crate) struct Switches(Rc<RefCell<Shown>>);

/// What [`Switches`] holds.
#[derive(Debug, Default)]
struct Shown {
    /// The rows the tree was built from, once it has been.
    rows: Option<Vec<PanelRow>>,
    /// The state every switch among them shows.
    states: BTreeMap<ObjectId, bool>,
    /// The switches built for rows that came on to the screen.
    built: Vec<(ObjectId, glib::WeakRef<gtk4::CheckButton>)>,
}

impl Switches {
    /// The tree is built from these rows.
    fn begin(&self, rows: &[PanelRow]) {
        *self.0.borrow_mut() = Shown {
            rows: Some(rows.to_vec()),
            states: panel::switch_states(rows),
            built: Vec::new(),
        };
    }

    /// The state a group's switch is to show.
    fn state(&self, group: ObjectId) -> Option<bool> {
        self.0.borrow().states.get(&group).copied()
    }

    /// A switch says it stands at `on`, and this answers whether that is a person's doing: one
    /// moved by [`Self::follow`] stands at the state held here already.
    fn pressed(&self, group: ObjectId, on: bool) -> bool {
        self.0.borrow_mut().states.insert(group, on) != Some(on)
    }

    /// A row's switch was built.
    fn built(&self, group: ObjectId, switch: &gtk4::CheckButton) {
        let mut shown = self.0.borrow_mut();
        // Rows scrolled away take their widgets with them.
        shown.built.retain(|(_, held)| held.upgrade().is_some());
        shown.built.push((group, switch.downgrade()));
    }

    /// Moves every switch to the state these rows give it, and answers whether that was all it
    /// took: `false` for another list, which is a tree to be built.
    pub(crate) fn follow(&self, rows: &[PanelRow]) -> bool {
        let built = {
            let mut shown = self.0.borrow_mut();
            if !shown
                .rows
                .as_deref()
                .is_some_and(|before| panel::alike_but_for_switches(before, rows))
            {
                return false;
            }
            shown.states = panel::switch_states(rows);
            shown.built.clone()
        };
        // The borrow has ended, because a switch moved here says so to its own handler, which asks
        // `pressed` whether a person moved it.
        for (group, switch) in built {
            if let (Some(switch), Some(on)) = (switch.upgrade(), self.state(group)) {
                switch.set_active(on);
            }
        }
        true
    }
}

/// The small pictures beside the lines of *What I Changed* in one tree (ADR 11535): the room for each is
/// built with its row, and the host fills it once it is drawn.
#[derive(Debug, Clone, Default)]
pub(crate) struct Steps(Rc<RefCell<Drawn>>);

/// What [`Steps`] holds.
#[derive(Debug, Default)]
struct Drawn {
    /// The pictures there are, with the samples each was made of.
    textures: BTreeMap<Moment, (std::sync::Arc<Vec<u8>>, gdk::Paintable)>,
    /// The rooms built for rows that came on to the screen.
    built: Vec<(Moment, glib::WeakRef<gtk4::Picture>)>,
}

impl Steps {
    /// The room for the picture of the line named `at`, with the picture where there is one.
    fn room(&self, at: Moment) -> gtk4::Picture {
        // What the sentence beside it says already, for a person who does not see it.
        let room = gtk4::Picture::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build();
        room.set_size_request(logical(step_pictures::WIDE), logical(step_pictures::HIGH));
        room.set_valign(gtk4::Align::Center);
        room.set_can_shrink(false);
        let mut drawn = self.0.borrow_mut();
        if let Some((_, texture)) = drawn.textures.get(&at) {
            room.set_paintable(Some(texture));
        }
        // Rows scrolled away take their widgets with them.
        drawn.built.retain(|(_, held)| held.upgrade().is_some());
        drawn.built.push((at, room.downgrade()));
        room
    }

    /// The lines whose room is within the part of `list` that is seen, from the top.
    fn in_sight(&self, list: &gtk4::ListView) -> Vec<Moment> {
        #[expect(clippy::cast_precision_loss, reason = "a list's height on a screen")]
        let tall = list.height() as f32;
        let mut seen: Vec<(f32, Moment)> = self
            .0
            .borrow()
            .built
            .iter()
            .filter_map(|(at, room)| {
                let room = room.upgrade().filter(WidgetExt::is_mapped)?;
                let bounds = room.compute_bounds(list)?;
                let within = bounds.y() + bounds.height() > 0.0 && bounds.y() < tall;
                (within && bounds.height() > 0.0).then_some((bounds.y(), *at))
            })
            .collect();
        seen.sort_by(|one, other| one.0.total_cmp(&other.0));
        seen.into_iter().map(|(_, at)| at).collect()
    }

    /// Puts what `pictures` has now into the rooms on the screen, and keeps it for those to come.
    fn show(&self, pictures: &StepPictures) {
        let built = {
            let mut drawn = self.0.borrow_mut();
            let here: Vec<Moment> = drawn
                .textures
                .keys()
                .copied()
                .chain(drawn.built.iter().map(|(at, _)| *at))
                .collect();
            for at in here {
                let Some(small) = pictures.picture(at) else {
                    drawn.textures.remove(&at);
                    continue;
                };
                let same = drawn
                    .textures
                    .get(&at)
                    .is_some_and(|(of, _)| std::sync::Arc::ptr_eq(of, &small.rgba));
                if !same && let Some(texture) = in_its_room(small) {
                    let made_of = std::sync::Arc::clone(&small.rgba);
                    drawn.textures.insert(at, (made_of, texture));
                }
            }
            drawn.built.clone()
        };
        for (at, room) in built {
            if let Some(room) = room.upgrade() {
                let drawn = self.0.borrow();
                room.set_paintable(drawn.textures.get(&at).map(|(_, texture)| texture));
            }
        }
    }
}

/// A picture's side as GTK states one.
fn logical(side: u32) -> i32 {
    i32::try_from(side).unwrap_or(i32::MAX)
}

/// `small` as something that is as large as its room, whatever the pixels of the screen are.
fn in_its_room(small: &Small) -> Option<gdk::Paintable> {
    #[expect(clippy::cast_precision_loss, reason = "less than a hundred")]
    let room = (step_pictures::WIDE as f32, step_pictures::HIGH as f32);
    as_large_as(small, room)
}

/// `small`, `wide` and `high` in the units a window is laid out in.
pub(crate) fn as_large_as(small: &Small, (wide, high): (f32, f32)) -> Option<gdk::Paintable> {
    let texture = crate::page::thumbnail(&small.image())
        .inspect_err(|error| {
            viewer_host::say!("note: a small picture cannot be shown: {error}");
        })
        .ok()?;
    let shot = gtk4::Snapshot::new();
    shot.append_texture(&texture, &gtk4::graphene::Rect::new(0.0, 0.0, wide, high));
    shot.to_paintable(Some(&gtk4::graphene::Size::new(wide, high)))
}

/// A tree on the screen, which follows a list of rows that has grown or changed without being built
/// again: what a person opened, chose and scrolled to stays, and so does the keyboard (ADR 11280).
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    /// The rows it shows.
    rows: Vec<PanelRow>,
    /// Those of the first level, as the list's model has them.
    store: gio::ListStore,
    /// The list, inside its scrolled window.
    list: gtk4::ListView,
    /// The pictures beside its lines.
    steps: Steps,
}

/// The line of *What I Changed* a row is, or is beneath.
fn line_of(row: &PanelRow) -> Option<Moment> {
    match row.action {
        RowAction::BackTo(at) | RowAction::TakeOut(at) => Some(at),
        _ => row.change.map(|change| change.at),
    }
}

/// The row at `position` of `list`, among those a person has opened.
fn row_at(list: &gtk4::ListView, position: u32) -> Option<gtk4::TreeListRow> {
    list.model()?.item(position).and_downcast()
}

/// What `row` of the list shows.
fn shown_by(row: &gtk4::TreeListRow) -> Option<PanelRow> {
    let held = row.item().and_downcast::<glib::BoxedAnyObject>()?;
    let row = held.borrow::<PanelRow>().clone();
    Some(row)
}

/// Every row a person has opened down to, with its position.
fn open_rows(list: &gtk4::ListView) -> Vec<(u32, gtk4::TreeListRow, PanelRow)> {
    let count = list.model().map_or(0, |model| model.n_items());
    (0..count)
        .filter_map(|position| {
            let row = row_at(list, position)?;
            let shown = shown_by(&row)?;
            Some((position, row, shown))
        })
        .collect()
}

/// Brings the row at `position` into sight and gives it the keyboard, once the list has laid it out.
fn enter(list: &gtk4::ListView, position: u32) {
    // An action of the list's own, which answers for a position it has.
    let _ = list.activate_action("list.scroll-to-item", Some(&position.to_variant()));
    let list = list.downgrade();
    glib::idle_add_local_once(move || {
        let Some(list) = list.upgrade() else {
            return;
        };
        let mut child = list.first_child();
        while let Some(widget) = child {
            let here = row_of(&widget).is_some_and(|row| row.position() == position);
            if here {
                widget.grab_focus();
                return;
            }
            child = widget.next_sibling();
        }
    });
}

impl Kept {
    /// Shows `rows` where they begin as the ones shown do, by changing only the lines that differ;
    /// `false` is another list altogether, which is a tree to be built.
    pub(crate) fn follow(&mut self, rows: &[PanelRow]) -> bool {
        let same = |pair: &(&PanelRow, &PanelRow)| pair.0 == pair.1;
        let head = self.rows.iter().zip(rows).take_while(same).count();
        if head == 0 {
            return false;
        }
        let (old, new) = (
            self.rows.get(head..).unwrap_or_default(),
            rows.get(head..).unwrap_or_default(),
        );
        let tail = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take_while(same)
            .count();
        let gone = old.len().saturating_sub(tail);
        let came = new
            .get(..new.len().saturating_sub(tail))
            .unwrap_or_default();
        if gone == 0 && came.is_empty() {
            return true;
        }
        let model = self.list.model().and_downcast::<gtk4::SingleSelection>();
        let opened: Vec<Moment> = open_rows(&self.list)
            .iter()
            .filter(|(_, row, _)| row.is_expanded())
            .filter_map(|(_, _, shown)| line_of(shown))
            .collect();
        // *All That Is Known About This File* stays open while one thing after another is taken out.
        let named: Vec<String> = open_rows(&self.list)
            .into_iter()
            .filter(|(_, row, shown)| row.is_expanded() && line_of(shown).is_none())
            .map(|(_, _, shown)| shown.label)
            .collect();
        let chosen = model
            .as_ref()
            .and_then(|model| row_at(&self.list, model.selected()))
            .and_then(|row| shown_by(&row))
            .and_then(|row| line_of(&row));
        let entered = self.list.focus_child().is_some();
        let came: Vec<glib::BoxedAnyObject> = came
            .iter()
            .map(|row| glib::BoxedAnyObject::new(row.clone()))
            .collect();
        self.store.splice(place(head), place(gone), &came);
        self.rows = rows.to_vec();
        for (_, row, shown) in open_rows(&self.list) {
            let stood_open = match line_of(&shown) {
                Some(at) => opened.contains(&at),
                None => shown.expanded || named.contains(&shown.label),
            };
            if row.depth() == 0 && stood_open {
                row.set_expanded(true);
            }
        }
        let again = open_rows(&self.list)
            .iter()
            .find(|(_, row, shown)| {
                row.depth() == 0 && chosen.is_some() && line_of(shown) == chosen
            })
            .map(|(position, _, _)| *position);
        if let (Some(model), Some(position)) = (model, again) {
            model.set_selected(position);
            if entered {
                enter(&self.list, position);
            }
        }
        true
    }

    /// The lines whose small picture a person would see now, from the top.
    pub(crate) fn steps_in_sight(&self) -> Vec<Moment> {
        self.steps.in_sight(&self.list)
    }

    /// The pictures there are by now beside their lines.
    pub(crate) fn show_the_steps(&self, pictures: &StepPictures) {
        self.steps.show(pictures);
    }

    /// Calls `moved` whenever other lines may have come into sight.
    pub(crate) fn when_it_moves(&self, moved: impl Fn() + Clone + 'static) {
        if let Some(down) = self.list.vadjustment() {
            let scrolled = moved.clone();
            down.connect_value_changed(move |_| scrolled());
            down.connect_changed(move |_| moved());
        }
    }

    /// What the lines of *What I Changed* on the screen say.
    #[cfg(test)]
    pub(crate) fn lines(&self) -> Vec<String> {
        open_rows(&self.list)
            .into_iter()
            .filter(|(_, _, row)| row.change.is_some())
            .map(|(_, _, row)| row.label)
            .collect()
    }

    /// Brings what was changed into sight, its heading with it, and gives the newest line the keyboard.
    pub(crate) fn enter_the_changes(&self) {
        let rows = open_rows(&self.list);
        let Some((newest, _, _)) = rows.iter().find(|(_, _, row)| row.change.is_some()) else {
            return;
        };
        if let Some(model) = self.list.model().and_downcast::<gtk4::SingleSelection>() {
            model.set_selected(*newest);
        }
        // From beneath, so that the list comes to stand with its heading at the top.
        for position in [
            place(rows.len()).saturating_sub(1),
            newest.saturating_sub(2),
        ] {
            let _ = self
                .list
                .activate_action("list.scroll-to-item", Some(&position.to_variant()));
        }
        enter(&self.list, *newest);
    }
}

/// A count of rows as GTK states one.
fn place(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// A scrollable tree over these rows, with `act` called for every row a person acts on. Enter on a row
/// that shows another place ends in `leave`, and on a layer it moves the switch.
///
/// `pictures` answers a file's own preview where the row asks for one, and is called from `bind`
/// — so a collection of a hundred files opens the embedded documents of the rows on the screen
/// and no others, which is the demand-driven rule §12.3.4's page list already follows. `switches`
/// holds this tree's switches from here on. The second answer is what the tree is followed by.
pub(crate) fn tree(
    rows: &[PanelRow],
    act: &Rc<dyn Fn(&RowAction)>,
    pictures: &Previews,
    switches: &Switches,
    leave: &Rc<dyn Fn()>,
) -> (gtk4::Widget, Kept) {
    switches.begin(rows);
    let first = store(rows);
    let model = gtk4::TreeListModel::new(first.clone(), false, false, |parent| {
        let row = parent.downcast_ref::<glib::BoxedAnyObject>()?;
        let children = row.borrow::<PanelRow>().children.clone();
        if children.is_empty() {
            return None;
        }
        Some(store(&children).upcast())
    });
    open_what_the_document_asked_for(&model);

    let factory = gtk4::SignalListItemFactory::new();
    let (entered, leave, states) = (Rc::clone(act), Rc::clone(leave), switches.clone());
    let act = Rc::clone(act);
    let pictures = Rc::clone(pictures);
    let switches = switches.clone();
    let steps = Steps::default();
    let rooms = steps.clone();
    let selection = gtk4::SingleSelection::new(Some(model));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);
    // The selection is made with its first row chosen, which nobody has done yet.
    selection.set_selected(gtk4::INVALID_LIST_POSITION);
    let list = gtk4::ListView::new(Some(selection), None::<gtk4::SignalListItemFactory>);
    let within = list.downgrade();
    factory.connect_bind(move |_, item| {
        let ground = within
            .upgrade()
            .map_or(LIGHT, |list| ground_under(list.color()));
        bind(item, &act, (&pictures, &rooms), &switches, ground);
    });
    list.set_factory(Some(&factory));
    crate::pages::by_enter(&list, move |list, position| {
        let row = list
            .model()
            .and_then(|model| model.item(position))
            .and_downcast::<gtk4::TreeListRow>()
            .and_then(|row| row.item())
            .and_downcast::<glib::BoxedAnyObject>();
        let Some(action) = row.map(|row| row.borrow::<PanelRow>().action.clone()) else {
            return;
        };
        match action {
            RowAction::Toggle { group, on, locked } => {
                let on = !states.state(group).unwrap_or(on);
                if !locked {
                    entered(&RowAction::Toggle { group, on, locked });
                }
            }
            RowAction::Type { .. } => {
                if let Some(place) = list.focus_child().and_then(|row| typed_place(&row)) {
                    ask_to_type(&place);
                }
            }
            action => {
                entered(&action);
                if action.goes_there() {
                    leave();
                }
            }
        }
    });
    open_by_arrows(&list);
    bind_again_on_another_theme(&list);

    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_child(Some(&list));
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    let kept = Kept {
        rows: rows.to_vec(),
        store: first,
        list,
        steps,
    };
    (scroller.upcast(), kept)
}

/// Right shows what is under the row the keyboard is on, and Left hides it, or goes to the row above it
/// where nothing is shown.
///
/// `GtkTreeExpander` has these keys itself and only while it has the focus, which in this list the row
/// around it has.
fn open_by_arrows(list: &gtk4::ListView) {
    let keys = gtk4::EventControllerKey::new();
    let within = list.downgrade();
    keys.connect_key_pressed(move |_, key, _, held| {
        let bare = !held.intersects(
            gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SHIFT_MASK,
        );
        let row = within
            .upgrade()
            .filter(|_| bare)
            .and_then(|list| Some((row_of(&list.focus_child()?)?, list)));
        let Some((row, list)) = row else {
            return glib::Propagation::Proceed;
        };
        match key {
            gdk::Key::Right if row.is_expandable() => row.set_expanded(true),
            gdk::Key::Left if row.is_expanded() => row.set_expanded(false),
            gdk::Key::Left => {
                let Some(above) = row.parent() else {
                    return glib::Propagation::Proceed;
                };
                if let Some(model) = list.model().and_downcast::<gtk4::SingleSelection>() {
                    model.set_selected(above.position());
                }
                enter(&list, above.position());
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    list.add_controller(keys);
}

/// The row of the tree a row's widget shows.
fn row_of(widget: &gtk4::Widget) -> Option<gtk4::TreeListRow> {
    widget
        .first_child()
        .and_downcast::<gtk4::TreeExpander>()?
        .list_row()
}

/// The darkest ground a light theme gives a list, near enough, and the lightest a dark one does.
///
/// GTK answers what colour text has and not what it stands on, so the ground is taken from the
/// text: what can be read on the lightest dark ground can be read on a darker one, and the other
/// way round.
const LIGHT: [u8; 3] = [0xeb, 0xeb, 0xeb];
/// See [`LIGHT`].
const DARK: [u8; 3] = [0x38, 0x38, 0x38];

/// The ground that text of `words` stands on.
fn ground_under(words: gdk::RGBA) -> [u8; 3] {
    if words.red() + words.green() + words.blue() > 1.5 {
        DARK
    } else {
        LIGHT
    }
}

/// Builds the rows on the screen again when the theme changes: an outline's colours are chosen for
/// the ground they stand on (ADR 11165).
fn bind_again_on_another_theme(list: &gtk4::ListView) {
    let Some(settings) = gtk4::Settings::default() else {
        return;
    };
    let handlers = ["gtk-application-prefer-dark-theme", "gtk-theme-name"].map(|name| {
        let list = list.downgrade();
        settings.connect_notify_local(Some(name), move |_, _| {
            let list = list.clone();
            // After the new theme's colours have reached the list.
            glib::idle_add_local_once(move || {
                if let Some(list) = list.upgrade() {
                    let factory = list.factory();
                    list.set_factory(None::<&gtk4::ListItemFactory>);
                    list.set_factory(factory.as_ref());
                }
            });
        })
    });
    let handlers = RefCell::new(Some(handlers));
    list.connect_destroy(move |_| {
        for handler in handlers.take().into_iter().flatten() {
            settings.disconnect(handler);
        }
    });
}

/// The rows of one level, as a list model.
fn store(rows: &[PanelRow]) -> gio::ListStore {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    for row in rows {
        store.append(&glib::BoxedAnyObject::new(row.clone()));
    }
    store
}

/// Opens every row whose document asked for it to be open.
///
/// §12.3.3 lets a document ask for an item to open — the sign of `/Count` — and every such item
/// is opened, however many: a cap here would leave items the file asked to show closed, which
/// is the file's outline drawn otherwise than it states (ADR 2814). The walk has an end without
/// one, because the rows do: `pdf_model::outline` reads at most its own `MAX_ITEMS`, so the model
/// cannot grow past that.
///
/// Expanding a row inserts its children after it, so the scan walks forward over a model that
/// grows underneath it — which is what makes one pass enough for a whole subtree.
fn open_what_the_document_asked_for(model: &gtk4::TreeListModel) {
    let mut index = 0_u32;
    while index < model.n_items() {
        if let Some(row) = model.row(index) {
            let wanted = row
                .item()
                .and_downcast::<glib::BoxedAnyObject>()
                .is_some_and(|held| held.borrow::<PanelRow>().expanded);
            if wanted && !row.is_expanded() {
                row.set_expanded(true);
            }
        }
        index = index.saturating_add(1);
    }
}

/// The switch of one layer's row, showing what the document has it at and saying so to `act` when a
/// person moves it.
fn switch_for(
    group: ObjectId,
    on: bool,
    locked: bool,
    act: &Rc<dyn Fn(&RowAction)>,
    switches: &Switches,
) -> gtk4::CheckButton {
    let switch = gtk4::CheckButton::new();
    switch.set_active(switches.state(group).unwrap_or(on));
    // Table 99's `/Locked`: "[t]he state of a locked group cannot be changed through the user
    // interface of an interactive PDF processor". An insensitive switch is the platform's own
    // way of saying so, and it is the clause obeyed rather than merely carried.
    switch.set_sensitive(!locked);
    // Connected *after* the state is set, so that showing the document's own answer is not
    // mistaken for a person changing it.
    let act = Rc::clone(act);
    let states = switches.clone();
    switch.connect_toggled(move |switch| {
        // Moved by `Switches::follow` to what the document has, and not by a person.
        if !states.pressed(group, switch.is_active()) {
            return;
        }
        act(&RowAction::Toggle {
            group,
            on: switch.is_active(),
            locked,
        });
    });
    switches.built(group, &switch);
    switch
}

/// `PanelRow::languages` is §14.9.2.1's: an outline entry's or a layer name's language is the
/// catalog's `/Lang`, and a §7.9.2.2.2 escape inside the title overrides it from where it
/// stands. `GtkAccessible` has no language property, so the label states each run the way this
/// toolkit states a text's language — a Pango language attribute over the run's bytes, which
/// GTK's AT-SPI text interface reports among the run's attributes and which Pango shapes and
/// chooses fonts by.
fn state_the_languages(label: &gtk4::Label, row: &PanelRow) {
    if row.languages.is_empty() {
        return;
    }
    let attributes = label.attributes().unwrap_or_default();
    for (index, (start, language)) in row.languages.iter().enumerate() {
        let end = row
            .languages
            .get(index.saturating_add(1))
            .map_or(row.label.len(), |(next, _)| *next);
        let mut attribute = pango::AttrLanguage::new(&pango::Language::from_string(language));
        // Pango's indices are `u32` bytes; a label past four gigabytes is not one a row
        // holds, and saturating keeps the run reaching the end rather than wrapping.
        attribute.set_start_index(u32::try_from(*start).unwrap_or(u32::MAX));
        attribute.set_end_index(u32::try_from(end).unwrap_or(u32::MAX));
        attributes.insert(attribute);
    }
    label.set_attributes(Some(&attributes));
}

/// What a row says beneath its name. The reason for something, which a `note`'s is, is no use cut off.
fn second_line(detail: &str, note: bool) -> gtk4::Label {
    let second = gtk4::Label::new(Some(&c_text::shown(detail)));
    second.set_xalign(0.0);
    if note {
        second.set_wrap(true);
    } else {
        second.set_ellipsize(pango::EllipsizeMode::End);
    }
    second.add_css_class("dim-label");
    second
}

/// The cells of a row, each beneath its heading.
///
/// Table 153's `/View D` asks for "all information in the Schema dictionary presented in a
/// multi- column format", and `/View T` for a subset of the same fields. A `GtkGrid` of
/// heading-and-value pairs is this toolkit's multi-column format; every other panel carries no
/// cells at all and falls to the one detail line (ADR 1215).
fn columns_of(row: &PanelRow) -> gtk4::Grid {
    let columns = gtk4::Grid::new();
    columns.set_column_spacing(12);
    for (at, cell) in row.cells.iter().enumerate() {
        let at = i32::try_from(at).unwrap_or(i32::MAX);
        // Table 155's `/N` is "[t]he textual field name that shall be presented to the user",
        // so the heading is the document's own word above the document's own value.
        let heading = gtk4::Label::new(Some(&c_text::shown(&cell.heading)));
        heading.set_xalign(0.0);
        heading.set_ellipsize(pango::EllipsizeMode::End);
        heading.add_css_class("dim-label");
        heading.add_css_class("caption");
        let value = gtk4::Label::new(Some(&c_text::shown(&cell.value)));
        value.set_xalign(0.0);
        value.set_ellipsize(pango::EllipsizeMode::End);
        columns.attach(&heading, at, 0, 1, 1);
        columns.attach(&value, at, 1, 1, 1);
    }
    columns
}

/// Builds the widgets for one row, which stands on `ground`, and wires what acting on it does.
fn bind(
    item: &glib::Object,
    act: &Rc<dyn Fn(&RowAction)>,
    (pictures, steps): (&Previews, &Steps),
    switches: &Switches,
    ground: [u8; 3],
) {
    let Some(item) = item.downcast_ref::<gtk4::ListItem>() else {
        return;
    };
    let Some(tree_row) = item.item().and_downcast::<gtk4::TreeListRow>() else {
        return;
    };
    let Some(held) = tree_row.item().and_downcast::<glib::BoxedAnyObject>() else {
        return;
    };
    let row = held.borrow::<PanelRow>().clone();
    // A sentence about the document is read and not chosen: the bar of the row in use would lie over
    // its dimmed words.
    item.set_selectable(!row.note);

    let line = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    // Table 153's `/View T` is "a small icon" and §12.3.6's three further layouts are built out
    // of thumbnails and previews of the attachments themselves. Which *kind* of thing a row is
    // stays `viewer_host::panel::Icon`'s, shared with `viewer-qt`; the icon's picture is the
    // running theme's, because the clause states no artwork at all (ADRs 1215, 1251).
    if let Some(picture) = row.picture {
        line.append(&picture_for(&row, picture, pictures));
    }
    if let Some(change) = row.change.filter(|change| change.pictured) {
        line.append(&steps.room(change.at));
    }
    if let RowAction::Toggle { group, on, locked } = row.action {
        line.append(&switch_for(group, on, locked, act, switches));
    }

    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    // The text fills the rest of the row, so that §12.3.3's "[c]licking the text" is the whole
    // row rather than the width of the string — a title of four characters would otherwise be a
    // four-character target.
    text.set_hexpand(true);
    let label = gtk4::Label::new(Some(&c_text::shown(&row.label)));
    label.set_xalign(0.0);
    if row.note {
        // A sentence is no use cut off.
        label.set_wrap(true);
    } else {
        label.set_ellipsize(pango::EllipsizeMode::End);
    }
    // `PanelRow::note` is a sentence *about* the document rather than a thing in it — §14.3.2's
    // heading, or "No articles in this document.". Adwaita's own dimmed style is what
    // this platform says that with, which is the whole of what a host adds to the decision.
    if row.note {
        label.add_css_class("dim-label");
    }
    // `PanelRow::emphasis` is §12.3.5.1's `/D` — "the document that shall be initially presented
    // in the user interface" — and the clause states no appearance for it. Adwaita's `heading`
    // class is what this platform has for "this row before the others"; `viewer-qt` says it with
    // a bold `Qt::FontRole` and `viewer-ui` with a bold face. Which row it is, is the one shared
    // decision (`viewer_host::panel::collection_rows`).
    if row.emphasis {
        label.add_css_class("heading");
    }
    if let Some(attributes) = item_style(&row, ground) {
        label.set_attributes(Some(&attributes));
    }
    if let Some(change) = row.change {
        stand(&label, change);
        // A narrow panel cuts a long sentence, and this is where the whole of it is read.
        line.set_tooltip_text(Some(&c_text::shown(&row.label)));
    }
    state_the_languages(&label, &row);
    if row.change.is_some_and(|change| change.pictured) {
        text.set_valign(gtk4::Align::Center);
    }
    text.append(&label);
    if row.cells.is_empty() {
        if let Some(detail) = row.detail.as_deref() {
            text.append(&second_line(detail, row.note));
        }
    } else {
        text.append(&columns_of(&row));
    }
    line.append(&text);

    let expander = gtk4::TreeExpander::new();
    expander.set_list_row(Some(&tree_row));
    expander.set_child(Some(&line));

    // §12.3.3: "[c]licking the text of any visible item activates the item". The gesture is on the
    // *text* rather than on the whole row, because a click on a layer's switch must change the
    // layer and not also activate the row the switch sits in.
    if !matches!(row.action, RowAction::Toggle { .. } | RowAction::Inert) {
        let click = gtk4::GestureClick::new();
        let act = Rc::clone(act);
        let action = row.action.clone();
        if let RowAction::Type { key, value } = action {
            // What the row says becomes the line to type in, under its own name.
            text.add_css_class(TYPED);
            text.set_cursor_from_name(Some("text"));
            let place = text.downgrade();
            let kept = Rc::clone(&act);
            let opens = move || {
                if let Some(place) = place.upgrade() {
                    type_in(&place, &key, &value, &kept);
                }
            };
            text.connect_local("notify::name", false, move |_| {
                opens();
                None
            });
            let place = text.downgrade();
            click.connect_released(move |_, _, _, _| {
                if let Some(place) = place.upgrade() {
                    ask_to_type(&place);
                }
            });
        } else {
            click.connect_released(move |_, _, _, _| act(&action));
        }
        text.add_controller(click);
    }

    item.set_child(Some(&expander));
}

/// The class of a row's text that becomes a line to type in.
const TYPED: &str = "quorra-typed-here";

/// The text of the row `widget` that is typed into, where it has one.
fn typed_place(widget: &gtk4::Widget) -> Option<gtk4::Box> {
    if widget.has_css_class(TYPED) {
        return widget.clone().downcast().ok();
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        if let Some(found) = typed_place(&widget) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// Turns the row's text into a line to type in: a click and Enter on the row are one thing, and the row
/// knows what it holds.
fn ask_to_type(place: &gtk4::Box) {
    // A name nobody reads, whose change is the row's own signal.
    place.set_widget_name("typing");
}

/// A line holding `value` in the row's place. Enter says what is in it under `key`, and so does leaving it
/// for another place once something was typed; Escape puts the row back as it was.
fn type_in(place: &gtk4::Box, key: &str, value: &str, act: &Rc<dyn Fn(&RowAction)>) {
    if place.widget_name() != "typing" {
        return;
    }
    let mut held = Vec::new();
    let mut child = place.first_child().and_then(|name| name.next_sibling());
    while let Some(widget) = child {
        child = widget.next_sibling();
        widget.set_visible(false);
        held.push(widget);
    }
    let line = gtk4::Entry::new();
    line.set_text(&c_text::shown(value));
    line.set_placeholder_text(Some(&viewer_host::about::spoken(key)));
    line.update_property(&[gtk4::accessible::Property::Label(
        &viewer_host::about::spoken(key),
    )]);
    line.set_hexpand(true);
    place.append(&line);
    let over = Rc::new(std::cell::Cell::new(false));
    let ends: Rc<dyn Fn(bool)> = {
        let (place, line, key, act) = (
            place.downgrade(),
            line.downgrade(),
            key.to_owned(),
            Rc::clone(act),
        );
        Rc::new(move |says: bool| {
            if over.replace(true) {
                return;
            }
            let typed = line.upgrade().map(|line| line.text().to_string());
            // After the key or the change of the keyboard's place that ended it: the answer builds this
            // list again.
            let (place, line, key, act) =
                (place.clone(), line.clone(), key.clone(), Rc::clone(&act));
            let held = held.clone();
            glib::idle_add_local_once(move || {
                if let (Some(place), Some(line)) = (place.upgrade(), line.upgrade()) {
                    let had = line.has_focus() || line.focus_child().is_some();
                    place.remove(&line);
                    for widget in &held {
                        widget.set_visible(true);
                    }
                    place.set_widget_name("");
                    if had && let Some(row) = place.ancestor(gtk4::ListView::static_type()) {
                        row.grab_focus();
                    }
                }
                if let (true, Some(typed)) = (says, typed) {
                    act(&RowAction::Say {
                        key,
                        value: Some(typed),
                    });
                }
            });
        })
    };
    let entered = Rc::clone(&ends);
    line.connect_activate(move |_| entered(true));
    let keys = gtk4::EventControllerKey::new();
    let escaped = Rc::clone(&ends);
    keys.connect_key_pressed(move |_, key, _, _| {
        if key != gdk::Key::Escape {
            return glib::Propagation::Proceed;
        }
        escaped(false);
        glib::Propagation::Stop
    });
    line.add_controller(keys);
    let leaving = gtk4::EventControllerFocus::new();
    let (began, typed) = (value.to_owned(), line.downgrade());
    leaving.connect_leave(move |_| {
        let changed = typed
            .upgrade()
            .is_some_and(|line| line.text().as_str() != c_text::shown(&began));
        ends(changed);
    });
    line.add_controller(leaving);
    line.grab_focus();
}

/// How a line of *What I Changed* stands: pale where it is taken back, struck through where it was taken
/// out by itself, and slanted where it is the point of a save. Its second line says so in words.
fn stand(label: &gtk4::Label, change: Change) {
    let attributes = pango::AttrList::new();
    match change.stands {
        Stands::Done => {}
        Stands::TakenBack => label.add_css_class("dim-label"),
        Stands::TakenOut => {
            label.add_css_class("dim-label");
            attributes.insert(pango::AttrInt::new_strikethrough(true));
        }
    }
    if change.saved {
        attributes.insert(pango::AttrInt::new_style(pango::Style::Italic));
    }
    label.set_attributes(Some(&attributes));
}

/// Table 151's `/C` and Table 152's italic and bold, as the attributes of the row's label.
///
/// Pango attributes rather than CSS, because the colour is the document's own and a stylesheet
/// per row would be a string built from it; an attribute covers the whole label, which is the
/// item's whole text. `None` on every panel's rows but the outline's, which leaves the label to
/// the theme.
fn item_style(row: &PanelRow, ground: [u8; 3]) -> Option<pango::AttrList> {
    let style = row.style?;
    let attributes = pango::AttrList::new();
    if let Some([red, green, blue]) = style.ink_on(ground) {
        // Pango's components are sixteen bits; 257 maps 255 onto 65535 exactly.
        let wide = |component: u8| u16::from(component) * 257;
        attributes.insert(pango::AttrColor::new_foreground(
            wide(red),
            wide(green),
            wide(blue),
        ));
    }
    if style.italic {
        attributes.insert(pango::AttrInt::new_style(pango::Style::Italic));
    }
    if style.bold {
        attributes.insert(pango::AttrInt::new_weight(pango::Weight::Bold));
    }
    Some(attributes)
}

/// The widget a row's [`Picture`] is drawn as.
///
/// The file's own preview where §12.3.6 asks for one and this host has decoded it; the icon
/// theme's picture for the kind otherwise, which is also what Table 153's `/View T` asks for
/// outright. The size is this toolkit's ink — the clause states "a small icon", "thumbnails" and
/// "a large size preview" and no measurement (ADR 1251).
pub(crate) fn picture_for(row: &PanelRow, picture: Picture, pictures: &Previews) -> gtk4::Widget {
    let side = match picture {
        Picture::Icon(_) => 0,
        Picture::Thumbnail(_) => 64,
        Picture::Preview(_) => 128,
    };
    if picture.wants_the_files_own_picture()
        && let RowAction::Extract { name } = &row.action
    {
        match pictures(name) {
            Preview::Drawn(Some(texture)) => {
                let image = gtk4::Image::from_paintable(Some(&texture));
                image.set_pixel_size(side);
                return image.upcast();
            }
            Preview::Drawn(None) => {}
            Preview::Busy => {
                let image = icon(picture, side);
                ask_again(&image, name.clone(), side, Rc::clone(pictures), 0);
                return image.upcast();
            }
        }
    }
    icon(picture, side).upcast()
}

/// The icon theme's picture for `picture`'s kind, at `side` pixels, or the theme's large size
/// where `side` is zero.
fn icon(picture: Picture, side: i32) -> gtk4::Image {
    let image = gtk4::Image::from_icon_name(picture.kind().theme_name());
    if side == 0 {
        image.set_icon_size(gtk4::IconSize::Large);
    } else {
        image.set_pixel_size(side);
    }
    image
}

/// Asks for `name`'s preview again once the host is free, and puts it in `image` in place of the
/// icon: GTK binds a row once, when it lays it out, and a row laid out inside a command would
/// otherwise keep its icon until it scrolled away and back (review 2393, H13).
///
/// `crate::pages`'s retry, at its waits: the idle queue first, then doubling to a ceiling, so a
/// host held by a modal question costs a wakeup a second and not a spinning processor. Held
/// weakly, so a row that is gone is not asked for again; `retry` counts the times it has been.
fn ask_again(image: &gtk4::Image, name: String, side: i32, pictures: Previews, retry: u32) {
    let weak = image.downgrade();
    let ask = move || {
        let Some(image) = weak.upgrade() else {
            return;
        };
        match pictures(&name) {
            Preview::Drawn(Some(texture)) => {
                image.set_paintable(Some(&texture));
                image.set_pixel_size(side);
            }
            Preview::Drawn(None) => {}
            Preview::Busy => ask_again(&image, name, side, pictures, retry.saturating_add(1)),
        }
    };
    match crate::pages::wait_before(retry) {
        None => {
            glib::idle_add_local_once(ask);
        }
        Some(wait) => {
            glib::timeout_add_local_once(wait, ask);
        }
    }
}

/// §12.3.6's `FreeForm`, which is a surface rather than a list.
///
/// > The FreeForm layout provides a simple layout, in which thumbnails for each item in the
/// > collection contents are displayed at a random location on the view.
///
/// A `GtkFixed` is this toolkit's surface with places on it, and the places are
/// `viewer_host::panel::scattered`'s so that the three windows put the same file in the same
/// spot. The rows that are sentences rather than files go under it, because a scatter is where
/// the *files* go (ADR 1251).
pub(crate) fn scatter(
    rows: &[PanelRow],
    act: &Rc<dyn Fn(&RowAction)>,
    pictures: &Previews,
) -> gtk4::Widget {
    let surface = gtk4::Fixed::new();
    let mut sentences = Vec::new();
    for row in rows {
        let RowAction::Extract { name } = &row.action else {
            sentences.push(row);
            continue;
        };
        let item = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        if let Some(picture) = row.picture {
            item.append(&picture_for(row, picture, pictures));
        }
        let label = gtk4::Label::new(Some(&c_text::shown(&row.label)));
        label.set_ellipsize(pango::EllipsizeMode::End);
        label.set_max_width_chars(12);
        item.append(&label);
        let click = gtk4::GestureClick::new();
        let act = Rc::clone(act);
        let action = row.action.clone();
        click.connect_released(move |_, _, _, _| act(&action));
        item.add_controller(click);
        let (across, down) = panel::scattered(name);
        let room = f64::from(SCATTER_ROOM);
        surface.put(&item, f64::from(across) * room, f64::from(down) * room);
    }
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    surface.set_size_request(0, SCATTER_ROOM.saturating_add(SCATTER_ITEM));
    column.append(&surface);
    for row in sentences {
        let label = gtk4::Label::new(Some(&c_text::shown(&row.label)));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.add_css_class("dim-label");
        column.append(&label);
    }
    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_child(Some(&column));
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.upcast()
}

/// How much room §12.3.6's `FreeForm` scatters its thumbnails over, in logical pixels.
///
/// Ink rather than a reading: the clause asks for "a random location on the view" and states no
/// extent. Six hundred is twice the panel's own width, so a scatter is a scatter and the
/// `GtkScrolledWindow` around it reaches the rest (ADR 1251).
const SCATTER_ROOM: i32 = 600;

/// How much room one of those thumbnails takes under its own place.
const SCATTER_ITEM: i32 = 96;

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gtk4::prelude::*;
    use viewer_host::panel::{Icon, Picture};
    use viewer_host::{ItemStyle, PanelRow, RowAction};

    use super::{DARK, LIGHT, Preview, Previews, Switches, ground_under, item_style, picture_for};

    /// The switches on the screen go to the states the document has without the tree being built
    /// again, and one moved so is not taken for a person's press; another list is another tree
    /// (ADR 9769).
    #[gtk4::test]
    fn switches_follow_the_document_and_press_nothing() {
        let group = |number| pdf_syntax::ObjectId::new(number, 0);
        let row = |number, on| PanelRow {
            action: RowAction::Toggle {
                group: group(number),
                on,
                locked: false,
            },
            ..PanelRow::saying("a layer")
        };
        let switches = Switches::default();
        assert!(!switches.follow(&[row(1, true)]), "no tree is built yet");
        switches.begin(&[row(1, true), row(2, false)]);
        let presses = Rc::new(Cell::new(0_u32));
        let built: Vec<gtk4::CheckButton> = [(1, true), (2, false)]
            .map(|(number, on)| {
                let switch = gtk4::CheckButton::new();
                switch.set_active(on);
                let (states, presses) = (switches.clone(), Rc::clone(&presses));
                switch.connect_toggled(move |switch| {
                    if states.pressed(group(number), switch.is_active()) {
                        presses.set(presses.get().saturating_add(1));
                    }
                });
                switches.built(group(number), &switch);
                switch
            })
            .into();
        built[1].set_active(true);
        assert_eq!(presses.get(), 1, "a person's press is one");
        assert!(switches.follow(&[row(1, false), row(2, true)]));
        assert!(!built[0].is_active(), "the other of the pair went off");
        assert!(built[1].is_active());
        assert_eq!(presses.get(), 1, "and nobody pressed it");
        assert!(!switches.follow(&[row(1, false)]), "another list");
    }

    /// A preview asked for while the host is held is drawn once the host is free: the row starts
    /// with the kind's icon and the retry puts the file's own picture in its place (review 2393,
    /// H13). Run under a display.
    #[gtk4::test]
    fn a_preview_asked_while_the_host_is_busy_is_drawn_once_it_is_free() {
        let busy = Rc::new(Cell::new(true));
        let asked = Rc::new(Cell::new(0_u32));
        let texture = gtk4::gdk::MemoryTexture::new(
            1,
            1,
            gtk4::gdk::MemoryFormat::R8g8b8a8,
            &gtk4::glib::Bytes::from_static(&[255, 0, 0, 255]),
            4,
        );
        let pictures: Previews = {
            let (busy, asked) = (Rc::clone(&busy), Rc::clone(&asked));
            Rc::new(move |_| {
                asked.set(asked.get().saturating_add(1));
                if busy.get() {
                    Preview::Busy
                } else {
                    Preview::Drawn(Some(texture.clone()))
                }
            })
        };
        let row = PanelRow {
            action: RowAction::Extract {
                name: "a.pdf".to_owned(),
            },
            ..PanelRow::item("a.pdf".to_owned())
        };
        let image = picture_for(&row, Picture::Thumbnail(Icon::Image), &pictures)
            .downcast::<gtk4::Image>()
            .expect("an image");
        assert_eq!(image.storage_type(), gtk4::ImageType::IconName);
        // The host is held through the first retry, and free by the next.
        let context = gtk4::glib::MainContext::default();
        while asked.get() < 2 {
            context.iteration(true);
        }
        assert_eq!(image.storage_type(), gtk4::ImageType::IconName);
        busy.set(false);
        while image.storage_type() != gtk4::ImageType::Paintable {
            context.iteration(true);
        }
        assert_eq!(
            asked.get(),
            3,
            "asked once more, and no more after it was drawn"
        );
    }

    /// Table 151's `/C` and Table 152's flags reach the label as Pango attributes, and a row that
    /// states none of them is left to the theme.
    #[test]
    fn an_outline_rows_colour_and_style_are_its_labels_attributes() {
        let plain = PanelRow::item("Chapter".to_owned());
        assert!(
            item_style(&plain, LIGHT).is_none(),
            "not an outline row: the theme's ink"
        );

        let styled = PanelRow {
            action: RowAction::Inert,
            style: Some(ItemStyle {
                ink: [255, 0, 0],
                italic: true,
                bold: true,
            }),
            ..PanelRow::item("Chapter".to_owned())
        };
        let attributes = item_style(&styled, [0, 0, 0])
            .expect("a row stating a colour has attributes")
            .to_str()
            .to_string();
        for wanted in ["foreground #ffff00000000", "style italic", "weight bold"] {
            assert!(attributes.contains(wanted), "{wanted} in {attributes}");
        }

        // Black, stated or Table 151's default, is the theme's own text on either ground.
        let black = PanelRow {
            style: Some(ItemStyle {
                ink: [0, 0, 0],
                italic: false,
                bold: false,
            }),
            ..PanelRow::item("Chapter".to_owned())
        };
        for ground in [LIGHT, DARK] {
            let attributes = item_style(&black, ground).expect("an outline row");
            assert!(!attributes.to_str().contains("foreground"));
        }
        assert_eq!(ground_under(gtk4::gdk::RGBA::WHITE), DARK);
        assert_eq!(ground_under(gtk4::gdk::RGBA::BLACK), LIGHT);
    }
}
