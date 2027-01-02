//! ISO 32000-2 §12.3.4's panel: one row per page, with the producer's miniature where there is one.
//!
//! > A PDF document may contain thumbnail images representing the contents of its pages in
//! > miniature form. An interactive PDF processor may display these images on the screen, allowing
//! > the user to navigate to a page by clicking its thumbnail image
//!
//! Both halves of that sentence are here: the pictures, and the click.
//!
//! # The list is virtual, and that is the requirement rather than the technique
//!
//! `CLAUDE.md` section 2 forbids thumbnail generation on the launch path by name, and
//! [`viewer_core::Query::Thumbnail`] answers one page at a time so that a host can obey it — *"the
//! panel knows which eight it is showing; this crate does not"*. A [`gtk4::GridView`] of one column binds a row
//! only when it is about to be shown, so the decode happens in [`bind`] and nowhere else: opening
//! this tab on a thousand-page document asks for the dozen rows on the screen, and scrolling asks
//! for the rows it scrolls onto. What is held afterwards is [`viewer_host::Miniatures`]' business
//! and is bounded there.
//!
//! **A page with no `/Thumb` is still a row.** The clause's NOTE says thumbnails "are not required,
//! and can be included for some pages and not for others", so a list of only the pages carrying one
//! would be a list of the document's *thumbnails* rather than of its pages — and the row still
//! navigates, because §12.4.2's label is what identifies a page to a reader whatever the producer
//! chose to draw.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, glib};

use viewer_host::Held;
use viewer_host::page_choice::{PageChoice, Rows};

/// How tall a row's picture is allowed to be, in logical pixels.
///
/// A choice, and the same one the tier-2 host's sidebar makes: about 140 logical pixels shows a
/// portrait page's miniature at roughly the size a producer writes one — Table 87's examples are a
/// few score samples on a side — with a line for the page's label under it. A `GtkPicture` scales
/// to fit within it, so a landscape miniature is narrower and not cropped.
const PICTURE_HEIGHT: i32 = 140;

/// What one row needs, once the host has decoded it.
pub(crate) type Row = Rc<Held<gdk::MemoryTexture>>;

/// The host's answer for one row.
pub(crate) enum Answer {
    /// The row's label and miniature.
    Row(Row),
    /// The host cannot answer yet — it is held by a command, or the confined window has asked
    /// the worker and its answer has not arrived (ADR 5294) — and can answer later.
    Busy,
    /// The host is gone, and no answer will come.
    Gone,
}

/// The first wait between asking a busy host again, after the one retry the idle queue makes.
///
/// One frame at sixty a second: a row asked again inside the frame it was first drawn in is drawn
/// with its picture before a reader could see it without one.
const FIRST_WAIT: Duration = Duration::from_millis(16);

/// The longest wait between asking a busy host again.
///
/// A choice, and what it buys is stated in [`wait_before`]: a row whose host stays busy is asked
/// once a second, which is a dozen wakeups a second for a screen of rows and nothing a processor
/// notices, and its picture appears within a second of the host coming free.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// How long to wait before asking a busy host for a row the `retry`th time, counting from zero:
/// the idle queue for the first, then [`FIRST_WAIT`] doubled each time up to [`LONGEST_WAIT`].
///
/// **Bounded, because a host that never answers must not keep the main loop busy.** The host is
/// held only inside a command, and the idle queue runs after a command unwinds, so the first retry
/// is answered; but a command that runs a main loop of its own — a modal question asked inside it
/// — dispatches the idle queue while it is still held, and a retry that re-queued itself on idle
/// would then spin a processor for as long as the question stood open. Doubling to a ceiling costs
/// a handful of wakeups to reach the ceiling and one a second after it, whatever the wait.
pub(crate) fn wait_before(retry: u32) -> Option<Duration> {
    let doublings = retry.checked_sub(1)?;
    // not a repair: the doubling saturates at the ceiling, so a long wait costs nothing more.
    Some(
        2_u32
            .checked_pow(doublings)
            .and_then(|factor| FIRST_WAIT.checked_mul(factor))
            .map_or(LONGEST_WAIT, |wait| wait.min(LONGEST_WAIT)),
    )
}

/// Calls `entered` with the list and the row's place where a row is activated by Enter.
///
/// GTK says a row was activated and not by what: a double click says the same, whose first half has
/// acted already. The key is therefore marked on its way down and forgotten as it comes up.
pub(crate) fn by_enter(list: &gtk4::ListView, entered: impl Fn(&gtk4::ListView, u32) + 'static) {
    use gtk4::gdk::Key;

    let down = Rc::new(Cell::new(false));
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let marked = Rc::clone(&down);
    keys.connect_key_pressed(move |_, key, _, _| {
        marked.set(matches!(key, Key::Return | Key::KP_Enter | Key::ISO_Enter));
        glib::Propagation::Proceed
    });
    let marked = Rc::clone(&down);
    keys.connect_key_released(move |_, _, _, _| marked.set(false));
    list.add_controller(keys);
    list.connect_activate(move |list, position| {
        if down.replace(false) {
            entered(list, position);
        }
    });
}

/// What a person did to the list, which the host tells the rules of
/// [`viewer_host::page_choice::PageChoice`].
pub(crate) enum Act {
    /// The button went down on this page, or beside it in its row, with these keys held.
    Press(usize, gdk::ModifierType),
    /// It came up; `true` where it had moved away meanwhile.
    Release(bool),
    /// A rectangle was dragged, and these pages are chosen with it.
    Round(Vec<usize>),
    /// A key went down, where the pages stand as the last says.
    Key(gdk::Key, gdk::ModifierType, Rows),
    /// The list came on the screen, or went from it.
    Seen(bool),
}

/// The host's own part of [`Act`]: whether what was done was the list's, which only a key may not be.
pub(crate) type Acts = Rc<dyn Fn(Act) -> bool>;

/// How far the pointer moves with the button down before the press is a drag, in logical pixels: GTK's own
/// distance.
const A_DRAG: f64 = 8.0;

/// How many frames a row that is scrolled to is waited for: it is made by the next layout.
const FRAMES_TO_WAIT: u32 = 10;

/// The list of pages, kept as long as the window is: a change of the document changes its rows and leaves
/// where it is scrolled to.
///
/// What is chosen is [`PageChoice`]'s to say. The list's own selection is a picture of it
/// ([`Self::show`]), and the one thing GTK chooses by itself is what a rectangle is dragged round.
pub(crate) struct PageList {
    me: Weak<Self>,
    /// The list with the line under it.
    all: gtk4::Box,
    grid: gtk4::GridView,
    scroller: gtk4::ScrolledWindow,
    /// One row a page; a row's place is the page.
    store: gtk4::StringList,
    selection: gtk4::MultiSelection,
    /// How many are chosen.
    foot: gtk4::Label,
    /// The rows that are made now, by their places.
    bound: RefCell<HashMap<u32, gtk4::ListItem>>,
    row: Rc<dyn Fn(usize) -> Answer>,
    /// The selection is being set from the choice, and is nobody's rectangle.
    showing: Cell<bool>,
    /// The page the keyboard was on when the choice was last shown.
    at: Cell<Option<usize>>,
}

impl PageList {
    /// An empty list. `row` is asked for a page's label and miniature when its row is about to be seen, and
    /// `acts` is told what a person does. Both reach the host weakly, so neither keeps the window alive.
    pub(crate) fn new(row: &Rc<dyn Fn(usize) -> Answer>, acts: &Acts) -> Rc<Self> {
        let store = gtk4::StringList::new(&[]);
        let selection = gtk4::MultiSelection::new(Some(store.clone()));
        let grid = gtk4::GridView::new(Some(selection.clone()), None::<gtk4::ListItemFactory>);
        grid.set_min_columns(1);
        grid.set_max_columns(1);
        grid.set_enable_rubberband(true);
        grid.update_property(&[gtk4::accessible::Property::Label("Pages")]);

        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scroller.set_child(Some(&grid));
        scroller.set_vexpand(true);
        scroller.set_hexpand(true);
        let foot = gtk4::Label::builder()
            .visible(false)
            .wrap(true)
            .margin_top(4)
            .margin_bottom(4)
            .accessible_role(gtk4::AccessibleRole::Status)
            .build();
        let all = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        all.append(&scroller);
        all.append(&foot);

        let list = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            all,
            grid,
            scroller,
            store,
            selection,
            foot,
            bound: RefCell::default(),
            row: Rc::clone(row),
            showing: Cell::new(false),
            at: Cell::new(None),
        });
        list.make_rows();
        list.listen(acts);
        list
    }

    /// What is put into the panel.
    pub(crate) const fn widget(&self) -> &gtk4::Box {
        &self.all
    }

    fn make_rows(self: &Rc<Self>) {
        let factory = gtk4::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            if let Some(item) = item.downcast_ref::<gtk4::ListItem>() {
                // What a press and a key do is the host's to say.
                item.set_selectable(false);
                item.set_activatable(false);
            }
        });
        let me = Rc::downgrade(self);
        factory.connect_bind(move |_, item| {
            if let (Some(list), Some(item)) = (me.upgrade(), item.downcast_ref::<gtk4::ListItem>())
            {
                list.bound
                    .borrow_mut()
                    .insert(item.position(), item.clone());
                bind(item, &list.row, 0);
            }
        });
        let me = Rc::downgrade(self);
        factory.connect_unbind(move |_, item| {
            if let (Some(list), Some(item)) = (me.upgrade(), item.downcast_ref::<gtk4::ListItem>())
            {
                list.bound.borrow_mut().retain(|_, held| held != item);
            }
        });
        self.grid.set_factory(Some(&factory));
    }

    fn listen(self: &Rc<Self>, acts: &Acts) {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let (me, tell) = (Rc::downgrade(self), Rc::clone(acts));
        keys.connect_key_pressed(move |_, key, _, held| {
            let rows = me.upgrade().map(|list| list.rows());
            if rows.is_some_and(|rows| tell(Act::Key(key, held, rows))) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.grid.add_controller(keys);

        // Before the list's own, which would choose by rules of its own; a press between two pages is left
        // to it, and may begin a rectangle there.
        let drag = gtk4::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        drag.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let pressed = Rc::new(Cell::new(None));
        let (me, tell, down) = (Rc::downgrade(self), Rc::clone(acts), Rc::clone(&pressed));
        drag.connect_drag_begin(move |drag, x, y| {
            let on = me.upgrade().and_then(|list| list.page_at(x, y));
            down.set(on);
            if let Some((page, true)) = on {
                drag.set_state(gtk4::EventSequenceState::Claimed);
                tell(Act::Press(page, drag.current_event_state()));
                enter_soon(&me);
            }
        });
        let (me, tell) = (Rc::downgrade(self), Rc::clone(acts));
        drag.connect_drag_end(move |drag, x, y| {
            let moved = x.hypot(y) > A_DRAG;
            match pressed.take() {
                Some((_, true)) => {
                    tell(Act::Release(moved));
                }
                // Beside the page, and no rectangle came of it: as good as on the page.
                Some((page, false)) if !moved => {
                    tell(Act::Press(page, drag.current_event_state()));
                    tell(Act::Release(false));
                    enter_soon(&me);
                }
                _ => {}
            }
        });
        self.grid.add_controller(drag);

        let (me, tell) = (Rc::downgrade(self), Rc::clone(acts));
        self.selection.connect_selection_changed(move |_, _, _| {
            if let Some(list) = me.upgrade()
                && !list.showing.get()
            {
                let round = bits(&list.selection.selection());
                let tell = Rc::clone(&tell);
                glib::idle_add_local_once(move || {
                    tell(Act::Round(round));
                });
            }
        });

        // On the idle queue, since a panel is shown from within a command that holds the host.
        for shown in [true, false] {
            let tell = Rc::clone(acts);
            let soon = move |_: &gtk4::GridView| {
                let tell = Rc::clone(&tell);
                glib::idle_add_local_once(move || {
                    tell(Act::Seen(shown));
                });
            };
            if shown {
                self.grid.connect_map(soon);
            } else {
                self.grid.connect_unmap(soon);
            }
        }
    }

    /// The document has `choice`'s pages now, and `another` is whether it is another document than before.
    /// The rows that are made are asked for again; the list stays where it is scrolled to, and goes to the
    /// page in front where the document is another one.
    pub(crate) fn fill(&self, choice: &PageChoice, another: bool) {
        let followed = self.at.get().is_some_and(|at| self.is_in_sight(at));
        let (had, has) = (self.store.n_items(), place(choice.pages()));
        // At the end only: a list whose every row is replaced begins at its top again.
        self.showing.set(true);
        if has > had {
            let more = vec![""; choice.pages().saturating_sub(had as usize)];
            self.store.splice(had, 0, &more);
        } else if has < had {
            self.store.splice(has, had.saturating_sub(has), &[]);
        }
        self.showing.set(false);
        let bound: Vec<_> = self.bound.borrow().values().cloned().collect();
        for item in bound {
            bind(&item, &self.row, 0);
        }
        if another {
            self.at.set(None);
        } else if !followed {
            self.at.set(choice.at());
        }
        self.show(choice);
    }

    /// Shows what is chosen, and brings the page the keyboard is on into sight where it is another.
    pub(crate) fn show(&self, choice: &PageChoice) {
        let chosen = gtk4::Bitset::new_empty();
        for page in choice.chosen() {
            chosen.add(place(page));
        }
        let every = gtk4::Bitset::new_range(0, self.store.n_items());
        self.showing.set(true);
        self.selection.set_selection(&chosen, &every);
        self.showing.set(false);

        let says = choice.says();
        self.foot.set_label(says.as_deref().unwrap_or_default());
        self.foot.set_visible(says.is_some());
        self.grid
            .update_property(&[gtk4::accessible::Property::Description(
                says.as_deref().unwrap_or_default(),
            )]);

        if let Some(at) = choice.at()
            && self.at.replace(Some(at)) != Some(at)
        {
            let _ = self
                .grid
                .activate_action("list.scroll-to-item", Some(&place(at).to_variant()));
            if self.has_the_keyboard() {
                self.enter();
            }
        }
    }

    /// Whether the keyboard is in the list.
    fn has_the_keyboard(&self) -> bool {
        self.grid
            .state_flags()
            .contains(gtk4::StateFlags::FOCUS_WITHIN)
    }

    /// Gives the keyboard to the row of the page it is on in the choice. A row that is not made yet is made
    /// by the next layout, and gets it then.
    fn enter(&self) {
        let Some(at) = self.at.get().map(place) else {
            return;
        };
        if let Some(cell) = self.cell(at) {
            cell.grab_focus();
            return;
        }
        let _ = self
            .grid
            .activate_action("list.scroll-to-item", Some(&at.to_variant()));
        let me = self.me.clone();
        let frames = Cell::new(0_u32);
        self.grid.add_tick_callback(move |_, _| {
            let Some(list) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            frames.set(frames.get().saturating_add(1));
            if let Some(cell) = list.cell(at) {
                cell.grab_focus();
            } else if frames.get() < FRAMES_TO_WAIT {
                return glib::ControlFlow::Continue;
            }
            glib::ControlFlow::Break
        });
    }

    /// GTK's own widget round the row at `place`, where the row is made.
    fn cell(&self, place: u32) -> Option<gtk4::Widget> {
        self.bound.borrow().get(&place)?.child()?.parent()
    }

    /// The page whose row is at this point of the list, and whether the point is on the page itself rather
    /// than beside it.
    fn page_at(&self, x: f64, y: f64) -> Option<(usize, bool)> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place in a list in logical pixels, which a single holds to a small part of one"
        )]
        let point = gtk4::graphene::Point::new(x as f32, y as f32);
        let holds = |widget: &gtk4::Widget| {
            widget
                .compute_bounds(&self.grid)
                .is_some_and(|bounds| bounds.contains_point(&point))
        };
        self.bound.borrow().iter().find_map(|(place, item)| {
            let page = item.child()?;
            let cell = page.parent()?;
            holds(&cell).then(|| (*place as usize, holds(&page)))
        })
    }

    /// Whether some of the row of `page` can be seen.
    fn is_in_sight(&self, page: usize) -> bool {
        let Some(bounds) = self
            .cell(place(page))
            .and_then(|cell| cell.compute_bounds(&self.scroller))
        else {
            return false;
        };
        bounds.y() + bounds.height() > 0.0 && bounds.y() < self.height()
    }

    /// How much of the list is seen, in logical pixels.
    fn height(&self) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a widget's height, which is thousands"
        )]
        let height = self.scroller.height() as f32;
        height
    }

    /// How the pages stand.
    fn rows(&self) -> Rows {
        let bounds: Vec<_> = self
            .bound
            .borrow()
            .values()
            .filter_map(|item| item.child()?.parent()?.compute_bounds(&self.grid))
            .collect();
        let first = bounds.first();
        let across = first.map_or(1, |first| {
            bounds
                .iter()
                .filter(|other| (other.y() - first.y()).abs() < 1.0)
                .count()
        });
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "how many rows a list shows, which is not negative"
        )]
        let down = first.map_or(1, |first| {
            ((self.height() / first.height().max(1.0)) as usize).max(1)
        });
        Rows { across, down }
    }
}

/// The keyboard goes into the list, after the press that put it there is done with.
fn enter_soon(list: &Weak<PageList>) {
    let list = list.clone();
    glib::idle_add_local_once(move || {
        if let Some(list) = list.upgrade() {
            list.enter();
        }
    });
}

/// A page's place as GTK counts it.
fn place(page: usize) -> u32 {
    u32::try_from(page).unwrap_or(u32::MAX)
}

/// The places in `set`.
fn bits(set: &gtk4::Bitset) -> Vec<usize> {
    gtk4::BitsetIter::init_first(set).map_or_else(Vec::new, |(rest, first)| {
        std::iter::once(first)
            .chain(rest)
            .map(|place| place as usize)
            .collect()
    })
}

/// Builds the widgets for one row, asking the host for that page and no other.
///
/// A row the host could not answer for — which is a re-entrant call and nothing else, since every
/// page of an open document has a label — draws its number rather than nothing, because a blank row
/// in a list of pages is a page a reader cannot find their way to. A row that showed this page before keeps
/// what it showed until the answer is there.
///
/// **And it is asked again once the host is free**, because that first draw is the only one GTK
/// makes: a list binds a row when it lays it out and not again until it scrolls away and back. A
/// document arriving in a tab moves the view between notebook pages from inside a command, which
/// lays out the list while the host is held, and a row answered then would keep no Table 31
/// `/Thumb`. The retry is on the idle queue, which runs after the command has unwound, and only
/// while the item still holds the same page (ADR 1303); a host still busy then is asked again at
/// the waits [`wait_before`] gives, and a host that is gone is not asked again (ADR 4594).
/// `retry` counts the times this row has been asked again.
fn bind(item: &gtk4::ListItem, row: &Rc<dyn Fn(usize) -> Answer>, retry: u32) {
    let Some(index) = index_of(item) else {
        return;
    };
    let answered = match row(index) {
        Answer::Row(answered) => Some(answered),
        Answer::Busy => {
            let (again, row) = (item.clone(), Rc::clone(row));
            let next = retry.saturating_add(1);
            let ask = move || {
                if index_of(&again) == Some(index) {
                    bind(&again, &row, next);
                }
            };
            match wait_before(retry) {
                None => {
                    glib::idle_add_local_once(ask);
                }
                Some(wait) => {
                    glib::timeout_add_local_once(wait, ask);
                }
            }
            if item
                .child()
                .is_some_and(|shown| shown.widget_name() == name_of(index))
            {
                return;
            }
            None
        }
        Answer::Gone => None,
    };

    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    column.set_widget_name(&name_of(index));
    column.set_margin_top(4);
    column.set_margin_bottom(4);
    // As wide as the page and its label: beside them a rectangle may begin.
    column.set_halign(gtk4::Align::Center);
    if let Some(texture) = answered.as_ref().and_then(|row| row.picture.as_ref()) {
        let picture = gtk4::Picture::for_paintable(texture);
        picture.set_size_request(-1, PICTURE_HEIGHT);
        picture.set_can_shrink(true);
        column.append(&picture);
    }
    let named = answered.as_ref().map_or_else(
        || format!("Page {}", index.saturating_add(1)),
        |row| row.label.clone(),
    );
    let label = gtk4::Label::new(Some(&named));
    label.set_ellipsize(pango::EllipsizeMode::End);
    column.append(&label);
    item.set_child(Some(&column));
}

/// The widget name a row has that shows page `index`.
fn name_of(index: usize) -> String {
    format!("page-{index}")
}

/// The page index a list item is showing, or `None` for an item holding nothing.
fn index_of(item: &gtk4::ListItem) -> Option<usize> {
    item.item()
        .is_some()
        .then(|| usize::try_from(item.position()).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use gtk4::glib::translate::IntoGlib as _;

    use super::*;

    /// The first retry is the idle queue's, the next waits a frame, and each after doubles to the
    /// ceiling and stays there.
    #[test]
    fn a_busy_host_is_asked_again_at_doubling_waits_up_to_a_ceiling() {
        assert_eq!(wait_before(0), None);
        assert_eq!(wait_before(1), Some(FIRST_WAIT));
        assert_eq!(wait_before(2), Some(FIRST_WAIT * 2));
        assert_eq!(wait_before(3), Some(FIRST_WAIT * 4));
        assert_eq!(wait_before(7), Some(LONGEST_WAIT));
        assert_eq!(wait_before(u32::MAX), Some(LONGEST_WAIT));
    }

    /// A host that never answers costs a row a few wakeups and then one a second: an hour of it is
    /// about 3 600, where a retry on the idle queue asked once per pass of the main loop for as
    /// long as it ran.
    #[test]
    fn an_hour_of_a_host_that_never_answers_costs_a_row_one_wakeup_a_second() {
        let hour = Duration::from_secs(3600);
        let (mut waited, mut wakeups) = (Duration::ZERO, 0_u32);
        while waited < hour {
            waited += wait_before(wakeups).unwrap_or_default();
            wakeups += 1;
        }
        assert!(wakeups <= 3600 + 8, "{wakeups} wakeups in an hour");
    }

    /// A row activated while Enter is down is Enter's; one activated by a double click, or after the key
    /// came up, is not (ADR 10758 point 5).
    #[gtk4::test]
    fn enter_is_told_from_a_double_click() {
        let rows = gtk4::StringList::new(&["one", "two"]);
        let list = gtk4::ListView::new(
            Some(gtk4::SingleSelection::new(Some(rows))),
            None::<gtk4::SignalListItemFactory>,
        );
        let entered = Rc::new(Cell::new(0_u32));
        let count = Rc::clone(&entered);
        by_enter(&list, move |_, at| {
            count.set(count.get().saturating_add(at).saturating_add(1));
        });
        let keys = list
            .observe_controllers()
            .iter::<glib::Object>()
            .filter_map(Result::ok)
            .filter_map(|controller| controller.downcast::<gtk4::EventControllerKey>().ok())
            .find(|keys| keys.propagation_phase() == gtk4::PropagationPhase::Capture)
            .expect("the list listens for its keys");
        let none = gdk::ModifierType::empty();
        let press = |key: gdk::Key| {
            let _: bool = keys.emit_by_name("key-pressed", &[&key.into_glib(), &0_u32, &none]);
        };
        let activate = || list.emit_by_name::<()>("activate", &[&1_u32]);

        activate();
        assert_eq!(entered.get(), 0, "a double click");
        press(gdk::Key::Return);
        activate();
        assert_eq!(entered.get(), 2, "Enter, on the second row");
        activate();
        assert_eq!(entered.get(), 2, "one press is one");
        press(gdk::Key::Return);
        keys.emit_by_name::<()>(
            "key-released",
            &[&gdk::Key::Return.into_glib(), &0_u32, &none],
        );
        activate();
        assert_eq!(entered.get(), 2, "the key is up again");
    }
}
