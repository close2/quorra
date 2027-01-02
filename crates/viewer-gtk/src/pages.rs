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
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, glib};

use viewer_host::Held;
use viewer_host::page_choice::{DropAt, EDGE_EVERY, PageChoice, Rectangle, Rows, edge_scroll};
use viewer_host::page_grid;

/// How much wider than its page a cell of the grid is at least, in logical pixels: room to begin a rectangle in.
const BETWEEN: i32 = 16;

/// How wide the slider for the size of the pages is.
const SLIDER: i32 = 160;

/// The class of the two boxes a row is made of: GTK's theme puts twelve pixels round every box in a grid, which
/// would be forty-eight beside a page on its side.
pub(crate) const ROW: &str = "page-row";

/// A page before there is a picture of it: paper of the usual shape.
const A_SHEET: f32 = 0.71;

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
    /// It went down there a second time at once.
    PressTwice(usize, gdk::ModifierType),
    /// It came up; `true` where it had moved away meanwhile.
    Release(bool),
    /// The pages chosen are dragged, and would stand there if they were let go now.
    Drag(Option<DropAt>),
    /// A rectangle was dragged, and these pages are chosen with it.
    Round(Vec<usize>),
    /// A key went down, where the pages stand as the last says.
    Key(gdk::Key, gdk::ModifierType, Rows),
    /// The list came on the screen, or went from it: [`PageList::is_seen`] says which.
    Seen,
    /// Other rows are in sight, or the same at another size.
    Moved,
    /// The grid's pages are to be so large.
    Size(f32),
    /// One step larger, or smaller.
    Step(bool),
}

/// The host's own part of [`Act`]: whether what was done was the list's, which only a key may not be.
pub(crate) type Acts = Rc<dyn Fn(Act) -> bool>;

/// How far the pointer moves with the button down before the press is a drag, in logical pixels: GTK's own
/// distance.
const A_DRAG: f64 = 8.0;

/// How many frames a row that is scrolled to is waited for: it is made by the next layout.
const FRAMES_TO_WAIT: u32 = 10;

/// How many frames the list takes to stand in another place or at another size: one for its room, one for the
/// cells made anew in it.
const FRAMES_TO_SETTLE: u32 = 3;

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
    /// How large the pages are, where the list is the grid.
    size: gtk4::Scale,
    /// The longer side of a page, in logical pixels.
    side: Cell<f32>,
    /// The list is the grid.
    open: Cell<bool>,
    /// The rows that are made now, by their places.
    bound: RefCell<HashMap<u32, gtk4::ListItem>>,
    row: Rc<dyn Fn(usize) -> Answer>,
    /// The selection is being set from the choice, and is nobody's rectangle.
    showing: Cell<bool>,
    /// The page the keyboard was on when the choice was last shown.
    at: Cell<Option<usize>>,
    /// How the cells were made last, which a row that waits for its host reads when it is answered.
    fitted: Rc<Cell<ShownAt>>,
    /// [`Self::settle`] is waiting for its frames.
    settling: Cell<bool>,
    /// Where the pages chosen go that are dragged.
    line: gtk4::Box,
    /// How many they are, beside the pointer.
    many: gtk4::Label,
    /// Where the pointer has them, in the part of the list that is seen; nowhere while none are dragged.
    dragged: Cell<Option<(f64, f64)>>,
    /// What the line says now.
    drop: Cell<Option<DropAt>>,
    /// The pages shown as cut.
    cut: RefCell<BTreeSet<usize>>,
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
            .hexpand(true)
            .accessible_role(gtk4::AccessibleRole::Status)
            .build();
        let size = gtk4::Scale::with_range(
            gtk4::Orientation::Horizontal,
            f64::from(page_grid::LEAST),
            f64::from(page_grid::MOST),
            f64::from(page_grid::LEAST) / 4.0,
        );
        size.set_draw_value(false);
        size.set_visible(false);
        size.set_halign(gtk4::Align::End);
        size.set_hexpand(true);
        size.set_size_request(SLIDER, -1);
        size.set_margin_end(8);
        size.set_tooltip_text(Some(page_grid::SIZE_OF_THE_PICTURES));
        size.update_property(&[gtk4::accessible::Property::Label(
            page_grid::SIZE_OF_THE_PICTURES,
        )]);
        let beneath = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        beneath.append(&foot);
        beneath.append(&size);
        let (line, many) = (
            gtk4::Box::new(gtk4::Orientation::Vertical, 0),
            gtk4::Label::new(None),
        );
        let over = gtk4::Overlay::new();
        over.set_child(Some(&scroller));
        for (shown, class) in [
            (line.upcast_ref::<gtk4::Widget>(), "page-drop"),
            (many.upcast_ref(), "page-many"),
        ] {
            shown.add_css_class(class);
            shown.set_halign(gtk4::Align::Start);
            shown.set_valign(gtk4::Align::Start);
            shown.set_can_target(false);
            shown.set_visible(false);
            over.add_overlay(shown);
        }
        let all = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        all.append(&over);
        all.append(&beneath);

        let list = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            all,
            grid,
            scroller,
            store,
            selection,
            foot,
            size,
            side: Cell::new(page_grid::IN_THE_LIST),
            open: Cell::new(false),
            bound: RefCell::default(),
            row: Rc::clone(row),
            showing: Cell::new(false),
            at: Cell::new(None),
            fitted: Rc::new(Cell::new(ShownAt {
                side: whole(page_grid::IN_THE_LIST),
                open: false,
            })),
            settling: Cell::new(false),
            line,
            many,
            dragged: Cell::new(None),
            drop: Cell::new(None),
            cut: RefCell::default(),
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
                bind(item, &list.row, &list.fitted, 0);
                list.pale(item);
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
        let last: Cell<Option<Pressed>> = Cell::new(None);
        let (me, tell, down) = (Rc::downgrade(self), Rc::clone(acts), Rc::clone(&pressed));
        drag.connect_drag_begin(move |drag, x, y| {
            let on = me.upgrade().and_then(|list| list.page_at(x, y));
            down.set(on);
            if let Some((page, true)) = on {
                drag.set_state(gtk4::EventSequenceState::Claimed);
                let (held, now) = (drag.current_event_state(), drag.current_event_time());
                // For the page of the first press, which may have scrolled the list.
                let first = last.take().filter(|first| {
                    (x - first.at.0).hypot(y - first.at.1) <= A_DRAG
                        && now.saturating_sub(first.when) < at_once(drag)
                });
                if let Some(first) = first {
                    tell(Act::PressTwice(first.page, held));
                } else {
                    last.set(Some(Pressed {
                        page,
                        at: (x, y),
                        when: now,
                    }));
                    tell(Act::Press(page, held));
                    enter_soon(&me);
                }
            }
        });
        let (me, tell, down) = (Rc::downgrade(self), Rc::clone(acts), Rc::clone(&pressed));
        drag.connect_drag_update(move |drag, x, y| {
            if let (Some(all), Some((_, true)), Some((left, top))) =
                (me.upgrade(), down.get(), drag.start_point())
                && (all.dragged.get().is_some() || x.hypot(y) > A_DRAG)
            {
                all.drag_to((left + x, top + y), &tell);
            }
        });
        let (me, tell) = (Rc::downgrade(self), Rc::clone(acts));
        drag.connect_drag_end(move |drag, x, y| {
            let carried = me
                .upgrade()
                .is_some_and(|list| list.dragged.take().is_some());
            let moved = carried || x.hypot(y) > A_DRAG;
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

        self.listen_to_the_size(acts);

        // On the idle queue, since a panel is shown from within a command that holds the host.
        let tell = Rc::clone(acts);
        let soon = move |_: &gtk4::GridView| {
            let tell = Rc::clone(&tell);
            glib::idle_add_local_once(move || {
                tell(Act::Seen);
            });
        };
        self.grid.connect_map(soon.clone());
        self.grid.connect_unmap(soon);
    }

    /// The slider, the wheel with Ctrl and two fingers make the grid's pages larger and smaller; and what is in
    /// sight is another after each of them, as after a scroll.
    fn listen_to_the_size(self: &Rc<Self>, acts: &Acts) {
        let (me, tell) = (Rc::downgrade(self), Rc::clone(acts));
        self.size.connect_value_changed(move |size| {
            if me.upgrade().is_some_and(|list| !list.showing.get()) {
                #[expect(clippy::cast_possible_truncation, reason = "a few hundred pixels")]
                tell(Act::Size(size.value() as f32));
            }
        });

        let wheel = gtk4::EventControllerScroll::new(
            gtk4::EventControllerScrollFlags::VERTICAL | gtk4::EventControllerScrollFlags::DISCRETE,
        );
        wheel.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let (me, tell) = (Rc::downgrade(self), Rc::clone(acts));
        wheel.connect_scroll(move |wheel, _, down| {
            let held = wheel
                .current_event_state()
                .contains(gdk::ModifierType::CONTROL_MASK);
            if held && me.upgrade().is_some_and(|list| list.open.get()) {
                tell(Act::Step(down < 0.0));
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        self.scroller.add_controller(wheel);

        let pinch = gtk4::GestureZoom::new();
        pinch.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let began = Rc::new(Cell::new(0.0_f32));
        let (me, from) = (Rc::downgrade(self), Rc::clone(&began));
        pinch.connect_begin(move |_, _| {
            let open = me.upgrade().filter(|list| list.open.get());
            from.set(open.map_or(0.0, |list| list.side.get()));
        });
        let tell = Rc::clone(acts);
        pinch.connect_scale_changed(move |_, scale| {
            if began.get() > 0.0 {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "how far two fingers went apart"
                )]
                tell(Act::Size(began.get() * scale as f32));
            }
        });
        self.scroller.add_controller(pinch);

        let bar = self.scroller.vadjustment();
        let tell = Rc::clone(acts);
        let moved = move |_: &gtk4::Adjustment| {
            let tell = Rc::clone(&tell);
            glib::idle_add_local_once(move || {
                tell(Act::Moved);
            });
        };
        bar.connect_value_changed(moved.clone());
        bar.connect_changed(moved);
        // The list is wider or narrower than it was: in the grid no page is wider than it.
        let me = Rc::downgrade(self);
        self.scroller.hadjustment().connect_changed(move |_| {
            let me = me.clone();
            glib::idle_add_local_once(move || {
                if let Some(list) = me.upgrade() {
                    list.fit_all();
                }
            });
        });
    }

    /// Every cell that is made has the size a page is shown with now, and as many stand beside one another as
    /// there is room for.
    fn fit_all(&self) {
        let at = self.shown_at();
        if self.fitted.replace(at) != at {
            for item in self.bound.borrow().values() {
                if let Some(cell) = item.child() {
                    fit(&cell, at);
                }
            }
        }
        // GTK makes thirty rows of cells of as many columns as the grid may have, in sight or not: with room for
        // six it makes 180, and with leave for 64 it made 1,920, two seconds of them in a document of 5,000 pages.
        // And it is told how many at least, or it reckons with the size a picture was drawn in, and one page on
        // its side takes a column from the grid.
        let columns = if at.open {
            let wide = self
                .bound
                .borrow()
                .values()
                .filter_map(|item| item.child()?.parent())
                .map(|cell| cell.measure(gtk4::Orientation::Horizontal, -1).0)
                .max()
                .unwrap_or_else(|| at.side.saturating_add(BETWEEN));
            self.scroller.width().checked_div(wide).unwrap_or(1)
        } else {
            1
        };
        let columns = u32::try_from(columns).unwrap_or(1).max(1);
        if self.grid.max_columns() != columns {
            // The least is never more than the most.
            self.grid.set_min_columns(1);
            self.grid.set_max_columns(columns);
        }
        self.grid.set_min_columns(columns);
    }

    /// The page the keyboard is on is in sight, once the list has been laid out in the place it was given.
    fn settle(&self) {
        if self.settling.replace(true) {
            return;
        }
        let me = self.me.clone();
        let frames = Cell::new(0_u32);
        self.grid.add_tick_callback(move |grid, _| {
            let Some(list) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            list.fit_all();
            frames.set(frames.get().saturating_add(1));
            if frames.get() < FRAMES_TO_SETTLE {
                return glib::ControlFlow::Continue;
            }
            list.settling.set(false);
            if let Some(at) = list.at.get().map(place) {
                let _ = grid.activate_action("list.scroll-to-item", Some(&at.to_variant()));
            }
            glib::ControlFlow::Break
        });
    }

    /// The list is the grid from now on, or is a list again, with its pages `side` large. The page the keyboard
    /// is on stays in sight.
    pub(crate) fn lay_out(&self, open: bool, side: f32) {
        let turned = self.open.replace(open) != open;
        if !turned && self.side.replace(side).to_bits() == side.to_bits() {
            return;
        }
        self.side.set(side);
        self.showing.set(true);
        self.size.set_visible(open);
        if open {
            self.size.set_value(f64::from(side));
        }
        self.showing.set(false);
        // A window is not to be held wide by what stands in the grid.
        let across = if open {
            gtk4::PolicyType::Automatic
        } else {
            gtk4::PolicyType::Never
        };
        self.scroller
            .set_policy(across, gtk4::PolicyType::Automatic);
        self.fit_all();
        self.settle();
    }

    /// How a cell is made now.
    fn shown_at(&self) -> ShownAt {
        // No page is wider than the grid, which has a page beside another only where there is room.
        let room = self.all.width().saturating_sub(BETWEEN.saturating_mul(3));
        let side = whole(self.side.get());
        ShownAt {
            side: if self.open.get() && room > 0 {
                side.min(room)
            } else {
                side
            },
            open: self.open.get(),
        }
    }

    /// The pages in sight, from the first to the one behind the last.
    pub(crate) fn in_sight(&self) -> Range<usize> {
        let seen: Vec<usize> = self
            .bound
            .borrow()
            .keys()
            .map(|place| *place as usize)
            .filter(|page| self.is_in_sight(*page))
            .collect();
        match (seen.iter().min(), seen.iter().max()) {
            (Some(first), Some(last)) => *first..last.saturating_add(1),
            _ => 0..0,
        }
    }

    /// There is another picture of each of `pages`.
    pub(crate) fn pictures_came(&self, pages: &[usize]) {
        for page in pages {
            let item = self.bound.borrow().get(&place(*page)).cloned();
            if let Some(item) = item {
                bind(&item, &self.row, &self.fitted, 0);
            }
        }
    }

    /// Whether the list, or the grid, is on the screen.
    pub(crate) fn is_seen(&self) -> bool {
        self.grid.is_mapped()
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
            bind(&item, &self.row, &self.fitted, 0);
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

        self.cut.replace(choice.cut().collect());
        for item in self.bound.borrow().values() {
            self.pale(item);
        }
        self.drop.set(choice.drop_at());
        self.many.set_label(&match choice.carries() {
            0 => String::new(),
            many => many.to_string(),
        });
        self.show_the_line();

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

    /// The pages chosen are dragged to this point of the part of the list that is seen. Near its upper and its
    /// lower edge the list scrolls on by itself for as long as they are held there.
    fn drag_to(&self, to: (f64, f64), tell: &Acts) {
        let begins = self.dragged.replace(Some(to)).is_none();
        if begins {
            let (me, tell) = (self.me.clone(), Rc::clone(tell));
            let went = Cell::new(0_i64);
            self.grid.add_tick_callback(move |_, clock| {
                let Some((list, (_, y))) = me
                    .upgrade()
                    .and_then(|list| list.dragged.get().map(|to| (list, to)))
                else {
                    return glib::ControlFlow::Break;
                };
                let every = i64::try_from(EDGE_EVERY.as_micros()).unwrap_or(i64::MAX);
                if clock.frame_time().saturating_sub(went.get()) < every {
                    return glib::ControlFlow::Continue;
                }
                went.set(clock.frame_time());
                #[expect(clippy::cast_possible_truncation, reason = "a place in a window")]
                let on = edge_scroll(y as f32, list.height());
                if on != 0.0 {
                    let bar = list.scroller.vadjustment();
                    bar.set_value(bar.value() + f64::from(on));
                }
                // The pages have gone on under the pointer, in the frame before this one at the latest.
                list.say_where(&tell);
                glib::ControlFlow::Continue
            });
        }
        self.say_where(tell);
    }

    fn say_where(&self, tell: &Acts) {
        let Some((x, y)) = self.dragged.get() else {
            return;
        };
        #[expect(clippy::cast_possible_truncation, reason = "a place in a window")]
        let (x, y) = (x as f32, y as f32);
        let high = self.height();
        // Over the page beside the panel they are going nowhere.
        #[expect(clippy::cast_precision_loss, reason = "a widget's width")]
        let inside = (0.0..=self.scroller.width() as f32).contains(&x);
        let at = inside
            .then(|| DropAt::near(self.cells(), (x, y.clamp(0.0, high)), self.rows().across))
            .flatten();
        tell(Act::Drag(at));
        self.show_the_line();
    }

    /// The pages that are in sight, with the place each has in the part of the list that is seen.
    fn cells(&self) -> Vec<(usize, Rectangle)> {
        let bound = self.bound.borrow();
        bound
            .iter()
            .filter(|(place, _)| self.is_in_sight(**place as usize))
            .filter_map(|(place, item)| {
                let cell = item.child()?.parent()?.compute_bounds(&self.scroller)?;
                let at = (cell.x(), cell.y(), cell.width(), cell.height());
                Some((*place as usize, at))
            })
            .collect()
    }

    /// The line stands where the dragged pages would go, and their number beside the pointer.
    fn show_the_line(&self) {
        /// How thick the line is, in logical pixels.
        const THICK: f32 = 4.0;

        let put = |shown: &gtk4::Widget, x: f32, y: f32| {
            shown.set_margin_start(whole(x).max(0));
            shown.set_margin_top(whole(y).max(0));
        };
        let line = self.drop.get().and_then(|drop| {
            let cells = self.cells();
            let (_, cell) = cells.iter().find(|(page, _)| *page == drop.page)?;
            Some(drop.line(*cell, self.rows().across, THICK))
        });
        self.line.set_visible(line.is_some());
        if let Some((x, y, wide, high)) = line {
            // As much of it as is in the list, which it lies over and not in.
            let all = self.height();
            let (top, foot) = (y.clamp(0.0, all - THICK), (y + high).clamp(THICK, all));
            put(self.line.upcast_ref(), x, top);
            self.line.set_size_request(whole(wide), whole(foot - top));
        }
        let at = self.dragged.get().filter(|_| !self.many.label().is_empty());
        self.many.set_visible(at.is_some());
        if let Some((x, y)) = at {
            // Right of the pointer and below it, as far as the list goes. Where it stood is a part of its measure.
            put(self.many.upcast_ref(), 0.0, 0.0);
            let (_, wide, _, _) = self.many.measure(gtk4::Orientation::Horizontal, -1);
            let (_, high, _, _) = self.many.measure(gtk4::Orientation::Vertical, -1);
            let room = |all: i32, of: i32| f64::from(all.saturating_sub(of).max(0));
            #[expect(clippy::cast_possible_truncation, reason = "a place in a window")]
            put(
                self.many.upcast_ref(),
                (x + 14.0).min(room(self.scroller.width(), wide)) as f32,
                (y + 14.0).min(room(self.scroller.height(), high)) as f32,
            );
        }
    }

    /// The row in `item` is paler where its page is cut.
    fn pale(&self, item: &gtk4::ListItem) {
        let is_cut = index_of(item).is_some_and(|page| self.cut.borrow().contains(&page));
        if let Some(cell) = item.child() {
            cell.set_opacity(if is_cut { 0.4 } else { 1.0 });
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
    pub(crate) fn enter(&self) {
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
            let held = item.child()?;
            let (page, cell) = (held.first_child()?, held.parent()?);
            holds(&cell).then(|| (*place as usize, holds(&page)))
        })
    }

    /// Whether some of the row of `page` can be seen.
    fn is_in_sight(&self, page: usize) -> bool {
        let Some(bounds) = self
            .cell(place(page))
            .filter(gtk4::Widget::is_child_visible)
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
            .filter_map(|item| item.child()?.parent())
            // GTK keeps cells it has given no place, all of them in one corner.
            .filter(gtk4::Widget::is_child_visible)
            .filter_map(|cell| cell.compute_bounds(&self.grid))
            .collect();
        let first = bounds.first();
        // As many as the fullest row has: the last one may have fewer.
        let mut beside = BTreeMap::new();
        for cell in &bounds {
            let row: &mut usize = beside.entry(whole(cell.y())).or_default();
            *row = row.saturating_add(1);
        }
        let across = beside.values().copied().max().unwrap_or(1);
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

/// A press on a page that a second one may follow at once.
#[derive(Debug, Clone, Copy)]
struct Pressed {
    page: usize,
    /// Where in the list that is seen.
    at: (f64, f64),
    /// In milliseconds of the display's clock.
    when: u32,
}

/// How a page is shown: how large, and whether in the grid.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ShownAt {
    side: i32,
    open: bool,
}

/// How soon a second press belongs to the first, in milliseconds.
fn at_once(gesture: &gtk4::GestureDrag) -> u32 {
    let stated = gesture
        .widget()
        .map_or(400, |widget| widget.settings().gtk_double_click_time());
    u32::try_from(stated).unwrap_or(400)
}

/// A length in whole logical pixels.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a length of a few hundred pixels"
)]
fn whole(length: f32) -> i32 {
    length.round() as i32
}

/// Gives the page in `cell` the size it is shown with: its longer side as long as the list says, and the cell
/// as high and in the grid as wide as that, so that every page stands in a place of one size.
fn fit(cell: &gtk4::Widget, at: ShownAt) {
    let side = f32::from(i16::try_from(at.side).unwrap_or(i16::MAX));
    cell.set_size_request(
        if at.open {
            at.side.saturating_add(BETWEEN)
        } else {
            -1
        },
        -1,
    );
    let Some(sheet) = cell
        .first_child()
        .and_then(|column| column.first_child())
        .and_downcast::<gtk4::Picture>()
    else {
        return;
    };
    let shape = sheet
        .paintable()
        .map(|picture| picture.intrinsic_aspect_ratio())
        .filter(|shape| *shape > 0.0);
    #[expect(clippy::cast_possible_truncation, reason = "a page's shape, near one")]
    let shape = shape.map_or(A_SHEET, |shape| shape as f32);
    let (wide, high) = if shape < 1.0 {
        (side * shape, side)
    } else {
        (side, side / shape)
    };
    let (wide, high) = (whole(wide).max(1), whole(high).max(1));
    sheet.set_size_request(wide, high);
    // A page lower than the others stands in the middle of its place, with its name where theirs is.
    let beside = at.side.saturating_sub(high);
    sheet.set_margin_top(beside / 2);
    sheet.set_margin_bottom(beside.saturating_sub(beside / 2));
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
fn bind(
    item: &gtk4::ListItem,
    row: &Rc<dyn Fn(usize) -> Answer>,
    at: &Rc<Cell<ShownAt>>,
    retry: u32,
) {
    let Some(index) = index_of(item) else {
        return;
    };
    let answered = match row(index) {
        Answer::Row(answered) => Some(answered),
        Answer::Busy => {
            let (again, row, at) = (item.clone(), Rc::clone(row), Rc::clone(at));
            let next = retry.saturating_add(1);
            let ask = move || {
                if index_of(&again) == Some(index) {
                    bind(&again, &row, &at, next);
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
    column.add_css_class(ROW);
    column.set_margin_top(4);
    column.set_margin_bottom(4);
    // As wide as the page and its label: beside them a rectangle may begin.
    column.set_halign(gtk4::Align::Center);
    let sheet = gtk4::Picture::new();
    sheet.add_css_class("page-sheet");
    sheet.set_can_shrink(true);
    sheet.set_halign(gtk4::Align::Center);
    sheet.set_paintable(answered.as_ref().and_then(|row| row.picture.as_ref()));
    column.append(&sheet);
    let named = answered.as_ref().map_or_else(
        || format!("Page {}", index.saturating_add(1)),
        |row| row.label.clone(),
    );
    let label = gtk4::Label::new(Some(&named));
    label.set_ellipsize(pango::EllipsizeMode::End);
    column.append(&label);
    let cell = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    cell.set_widget_name(&name_of(index));
    cell.add_css_class(ROW);
    cell.append(&column);
    fit(cell.upcast_ref(), at.get());
    // The same page is as pale as it was; of another one the list says so after this.
    cell.set_opacity(item.child().map_or(1.0, |before| before.opacity()));
    item.set_child(Some(&cell));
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
