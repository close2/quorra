//! The errands of the window without a document (ADR 11657): a tile for each, the dialogue of the one that
//! is done here, and the line at its end. Which there are and what comes next is
//! [`viewer_host::errand`]'s; the dialogues are the ones a document's window puts up.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use viewer_host::errand::desk::{Desk, STOP, Stage};
use viewer_host::errand::{Errand, HEADING};
use viewer_host::list_dialogue::ListAnswer;
use viewer_host::message_line::Act;
use viewer_host::picture::PictureSize;
use viewer_host::smaller::Did;
use viewer_host::start::Came;

use super::{ROOM, Window, words};
use crate::host::lists::list_dialogue;
use crate::host::smaller::Dialogue;

/// The least width of a tile, two of which stand beside each other in the column.
const TILE: i32 = 150;

/// The style class of what holds the tiles.
const TILES: &str = "errand-tiles";

/// What stands on the page for the errand, and over it.
pub(super) struct Errands {
    /// The line: what is being done, and what came of it.
    line: gtk4::Box,
    says: gtk4::Label,
    longer: gtk4::Label,
    buttons: gtk4::FlowBox,
    /// What the buttons are, so that they stay while they say the same.
    offered: RefCell<Vec<&'static str>>,
    /// The number of the stage that is shown.
    number: Cell<u64>,
    /// The dialogue that is rows, while it is up.
    in_rows: RefCell<Option<Dialogue>>,
    /// Whether a look is ahead already.
    waits: Cell<bool>,
}

impl Errands {
    /// The line, out of sight until there is something to say.
    pub(super) fn new() -> Self {
        let line = gtk4::Box::new(gtk4::Orientation::Vertical, ROOM / 4);
        line.set_visible(false);
        line.add_css_class("card");
        let says = words("");
        says.add_css_class("heading");
        says.set_accessible_role(gtk4::AccessibleRole::Status);
        let longer = words("");
        let buttons = gtk4::FlowBox::new();
        buttons.set_selection_mode(gtk4::SelectionMode::None);
        buttons.set_max_children_per_line(4);
        buttons.set_homogeneous(false);
        for part in [
            says.upcast_ref::<gtk4::Widget>(),
            longer.upcast_ref(),
            buttons.upcast_ref(),
        ] {
            part.set_margin_start(ROOM / 2);
            part.set_margin_end(ROOM / 2);
            line.append(part);
        }
        says.set_margin_top(ROOM / 2);
        buttons.set_margin_bottom(ROOM / 2);
        Self {
            line,
            says,
            longer,
            buttons,
            offered: RefCell::default(),
            number: Cell::new(0),
            in_rows: RefCell::default(),
            waits: Cell::new(false),
        }
    }

    /// The line's own widget.
    pub(super) const fn line(&self) -> &gtk4::Box {
        &self.line
    }
}

/// The tiles, in a row that breaks where the column is too narrow for it. Each is a button. Together they are
/// one stop of Tab, so that the last files below stay one step further, and the arrows go between them.
pub(super) fn tiles(me: &Rc<Window>) -> gtk4::Box {
    let all = gtk4::Box::new(gtk4::Orientation::Vertical, ROOM / 4);
    all.set_margin_top(ROOM);
    let over = words(HEADING);
    over.add_css_class("heading");
    all.append(&over);
    let flow = gtk4::FlowBox::new();
    // A flow box gives the keyboard to the place that is selected in it, so the one that is stands for the
    // tile the keyboard was on last. It says nothing to the eye.
    flow.set_selection_mode(gtk4::SelectionMode::Single);
    flow.add_css_class(TILES);
    without_a_mark(&flow);
    flow.set_homogeneous(true);
    flow.set_max_children_per_line(3);
    flow.set_row_spacing(6);
    flow.set_column_spacing(6);
    flow.update_property(&[gtk4::accessible::Property::Label(HEADING)]);
    let all_tiles: Vec<gtk4::Button> = Errand::ALL
        .into_iter()
        .map(|errand| tile(me, errand))
        .collect();
    for (at, tile) in all_tiles.iter().enumerate() {
        tile.set_focusable(at == 0);
        flow.append(tile);
        // The place in the flow is not a place for the keyboard: the button in it is.
        if let Some(place) = tile.parent() {
            place.set_focusable(false);
        }
    }
    if let Some(first) = flow.child_at_index(0) {
        flow.select_child(&first);
    }
    flow.add_controller(arrows(&flow, all_tiles));
    flow.add_controller(out_of(&all));
    all.append(&flow);
    all
}

/// Takes the colour of a selected place from `tiles`.
fn without_a_mark(tiles: &gtk4::FlowBox) {
    let sheet = gtk4::CssProvider::new();
    sheet.load_from_data(&format!(
        "flowbox.{TILES} > flowboxchild:selected {{ background: none; color: inherit; }}"
    ));
    gtk4::style_context_add_provider_for_display(
        &tiles.display(),
        &sheet,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Tab out of `tiles`, to what stands below them or above. A flow box goes to its own next place for it, and
/// stays where it is when none of them takes the keyboard.
fn out_of(tiles: &gtk4::Box) -> gtk4::EventControllerKey {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let tiles = tiles.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let (beside, way): (fn(&gtk4::Widget) -> Option<gtk4::Widget>, _) = match key {
            gdk::Key::Tab => (gtk4::Widget::next_sibling, gtk4::DirectionType::TabForward),
            gdk::Key::ISO_Left_Tab => {
                (gtk4::Widget::prev_sibling, gtk4::DirectionType::TabBackward)
            }
            _ => return glib::Propagation::Proceed,
        };
        let here = tiles.upgrade().map(gtk4::Box::upcast::<gtk4::Widget>);
        let mut next = here.as_ref().and_then(beside);
        while let Some(stop) = next {
            if stop.child_focus(way) {
                return glib::Propagation::Stop;
            }
            next = beside(&stop);
        }
        glib::Propagation::Proceed
    });
    keys
}

/// The arrows between the tiles, in their order: the one that has the keyboard is the one Tab comes back to.
fn arrows(flow: &gtk4::FlowBox, tiles: Vec<gtk4::Button>) -> gtk4::EventControllerKey {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let flow = flow.downgrade();
    keys.connect_key_pressed(move |_, key, _, held| {
        let Some(at) = tiles.iter().position(gtk4::Button::has_focus) else {
            return glib::Propagation::Proceed;
        };
        let mirrored = tiles[at].direction() == gtk4::TextDirection::Rtl;
        let on = match key {
            gdk::Key::Down => true,
            gdk::Key::Up => false,
            gdk::Key::Right => !mirrored,
            gdk::Key::Left => mirrored,
            _ => return glib::Propagation::Proceed,
        };
        let to = if on {
            at.checked_add(1)
        } else {
            at.checked_sub(1)
        };
        let Some(next) = to.and_then(|to| tiles.get(to)).filter(|_| held.is_empty()) else {
            return glib::Propagation::Proceed;
        };
        next.set_focusable(true);
        next.grab_focus();
        let place = next.parent().and_downcast::<gtk4::FlowBoxChild>();
        if let (Some(flow), Some(place)) = (flow.upgrade(), place) {
            flow.select_child(&place);
        }
        tiles[at].set_focusable(false);
        glib::Propagation::Stop
    });
    keys
}

fn tile(me: &Rc<Window>, errand: Errand) -> gtk4::Button {
    let inside = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    inside.set_margin_top(6);
    inside.set_margin_bottom(6);
    if let Some(picture) = crate::host::tools::picture(errand.command(), PictureSize::Ribbon) {
        picture.set_halign(gtk4::Align::Start);
        inside.append(&picture);
    }
    let name = words(errand.command());
    name.add_css_class("heading");
    let sentence = words(errand.sentence());
    sentence.add_css_class("dim-label");
    for label in [&name, &sentence] {
        // A label asks for the width of its words on one line, and the tiles would never stand side by side.
        label.set_max_width_chars(18);
        label.set_width_chars(14);
        inside.append(label);
    }
    let tile = gtk4::Button::new();
    tile.set_child(Some(&inside));
    tile.set_size_request(TILE, -1);
    tile.update_property(&[
        gtk4::accessible::Property::Label(errand.command()),
        gtk4::accessible::Property::Description(errand.sentence()),
    ]);
    let asks = Rc::downgrade(me);
    tile.connect_clicked(move |_| {
        if let Some(me) = asks.upgrade() {
            me.asks_for_the_file_of(errand);
        }
    });
    let target = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let dropped = Rc::downgrade(me);
    target.connect_drop(move |_, value, _, _| {
        let (Some(me), Ok(files)) = (dropped.upgrade(), value.get::<gdk::FileList>()) else {
            return false;
        };
        let named: Vec<String> = files.files().iter().map(|file| file.uri().into()).collect();
        let taken = me.start.borrow_mut().dropped_on(errand, &named);
        match taken {
            Ok(done) => me.goes_on(done),
            Err(why) => me.say(&why),
        }
        true
    });
    tile.add_controller(target);
    tile
}

impl Window {
    fn asks_for_the_file_of(self: &Rc<Self>, errand: Errand) {
        let dialog = gtk4::FileDialog::new();
        dialog.set_title(errand.asks_for());
        self.asks_for_a_file(&dialog, move |me, path| me.takes_up(errand, path));
    }

    fn takes_up(self: &Rc<Self>, errand: Errand, path: PathBuf) {
        let done = self.start.borrow_mut().takes_up(errand, path);
        self.goes_on(done);
    }

    /// Closes where the window is `done`, and shows the errand as it is now where it is not.
    fn goes_on(self: &Rc<Self>, done: bool) {
        if done {
            self.shown.close();
        } else {
            self.say("");
            self.errand();
        }
    }

    /// Shows the errand as it is now, and looks again when it says so.
    pub(super) fn errand(self: &Rc<Self>) {
        let wait = {
            let start = self.start.borrow();
            let Some(desk) = start.desk() else {
                return;
            };
            self.line(desk);
            if desk.number() != self.errands.number.replace(desk.number()) {
                self.put_up(desk);
            } else if let (Some(up), Stage::InRows(shown)) =
                (&*self.errands.in_rows.borrow(), desk.stage())
            {
                up.show(&shown);
            }
            desk.interval()
        };
        if let Some(wait) = wait
            && !self.errands.waits.replace(true)
        {
            let me = Rc::downgrade(self);
            glib::timeout_add_local_once(wait, move || {
                if let Some(me) = me.upgrade() {
                    me.errands.waits.set(false);
                    me.desk(|desk| {
                        desk.look(|| None);
                    });
                }
            });
        }
    }

    /// Does `what` with the errand and shows what came of it.
    fn desk(self: &Rc<Self>, what: impl FnOnce(&mut Desk)) {
        if let Some(desk) = self.start.borrow_mut().desk_mut() {
            what(desk);
        }
        self.errand();
    }

    /// The sentence and the buttons.
    fn line(self: &Rc<Self>, desk: &Desk) {
        let parts = &self.errands;
        parts.line.set_visible(!desk.says().is_empty());
        for (label, words) in [(&parts.says, desk.says()), (&parts.longer, desk.longer())] {
            if label.text() != words {
                label.set_text(words);
            }
            label.set_visible(!words.is_empty());
        }
        let offers = desk.offers();
        let mut labels: Vec<&'static str> = offers.iter().map(|act| act.label).collect();
        if desk.can_stop() {
            labels.push(STOP);
        }
        if *parts.offered.borrow() == labels {
            return;
        }
        while let Some(old) = parts.buttons.first_child() {
            parts.buttons.remove(&old);
        }
        for act in &offers {
            self.button(act.label, {
                let act = *act;
                move |me| me.offered(act)
            });
        }
        if desk.can_stop() {
            self.button(STOP, |me| me.desk(Desk::stop));
        }
        parts.buttons.set_visible(!labels.is_empty());
        *parts.offered.borrow_mut() = labels;
        // The dialogue it came from is gone, and the next press is most likely one of these.
        if !offers.is_empty() {
            let first = parts.buttons.child_at_index(0);
            glib::idle_add_local_once(move || {
                if let Some(button) = first.and_then(|place| place.child()) {
                    button.grab_focus();
                }
            });
        }
    }

    fn button(self: &Rc<Self>, label: &str, does: impl Fn(&Rc<Self>) + 'static) {
        let button = gtk4::Button::with_label(label);
        let me = Rc::downgrade(self);
        button.connect_clicked(move |_| {
            if let Some(me) = me.upgrade() {
                does(&me);
            }
        });
        self.errands.buttons.append(&button);
        if let Some(place) = button.parent() {
            place.set_focusable(false);
        }
    }

    fn offered(self: &Rc<Self>, act: Act) {
        let came = self.start.borrow_mut().offered(&act.does);
        match came {
            Came::Done => self.shown.close(),
            Came::Nothing => self.errand(),
            Came::Asks(asked) => {
                let me = Rc::downgrade(self);
                // Closed without an answer, it leaves the line as it stands.
                let _closing_it_asks_nothing =
                    list_dialogue(self.shown.upcast_ref(), asked, move |answer| {
                        if let Some(me) = me.upgrade() {
                            let done = me.start.borrow_mut().next_chosen(&answer);
                            me.goes_on(done);
                        }
                    });
            }
        }
    }

    /// Puts up the dialogue of the stage, in the place of the one before.
    fn put_up(self: &Rc<Self>, desk: &Desk) {
        if let Some(before) = self.errands.in_rows.take() {
            before.window.destroy();
        }
        let parent: &gtk4::Window = self.shown.upcast_ref();
        let me = Rc::downgrade(self);
        match desk.stage() {
            Stage::Nothing => {}
            Stage::Asks(asked) => {
                let number = desk.number();
                let asks = Rc::downgrade(self);
                let up = list_dialogue(parent, asked.clone(), move |answer: ListAnswer| {
                    if let Some(me) = me.upgrade() {
                        me.desk(|desk| desk.answered(answer));
                    }
                });
                up.connect_close_request(move |_| {
                    later_put_away(&asks, number);
                    glib::Propagation::Proceed
                });
            }
            Stage::InRows(shown) => {
                let (asks, closes, number) = (me.clone(), me.clone(), desk.number());
                let goes_back = me.clone();
                let up = Dialogue::put_up(
                    parent,
                    &shown,
                    Rc::new(move |did| {
                        if let Some(me) = me.upgrade() {
                            me.did(did);
                        }
                    }),
                    move || {
                        if let Some(me) = asks.upgrade() {
                            me.goes();
                        }
                    },
                    move || goes_back.upgrade().is_some_and(|me| me.goes_back()),
                    move || later_put_away(&closes, number),
                );
                *self.errands.in_rows.borrow_mut() = Some(up);
            }
        }
    }

    /// A person did this in the dialogue that is rows.
    fn did(self: &Rc<Self>, did: Did) {
        let mut copied = None;
        self.desk(|desk| {
            desk.did(did, || None);
            copied = desk.for_the_clipboard();
        });
        if let Some(copied) = copied {
            self.shown.clipboard().set_text(&copied);
        }
    }

    /// The button that goes on was pressed in it: its next step, or the place for the file.
    fn goes(self: &Rc<Self>) {
        let mut ready = false;
        self.desk(|desk| ready = desk.goes_on(|| None));
        if ready {
            self.asks_where();
        }
    }

    /// Back from a page that is looked at to the rows; whether one was.
    fn goes_back(self: &Rc<Self>) -> bool {
        let mut went = false;
        self.desk(|desk| went = desk.goes_back());
        went
    }

    /// Where the new file goes.
    fn asks_where(self: &Rc<Self>) {
        let asked = self.start.borrow().desk().and_then(Desk::asks_where);
        let Some((title, folder, name)) = asked else {
            return;
        };
        let over = self.errands.in_rows.borrow();
        let over = over
            .as_ref()
            .map_or_else(|| self.shown.clone().upcast(), |up| up.window.clone());
        let me = Rc::downgrade(self);
        crate::host::annotating::choose_a_place(&over, title, (folder, name), move |chosen| {
            let Some(me) = me.upgrade() else {
                return;
            };
            match chosen {
                Ok(place) => me.desk(|desk| desk.save(&place)),
                Err(said) => me.desk(|desk| desk.say(said)),
            }
        });
    }
}

/// Puts the dialogue of stage `number` away unless it was answered: a window says that it is closing before
/// its answer is handed on.
fn later_put_away(me: &std::rc::Weak<Window>, number: u64) {
    let me = me.clone();
    glib::idle_add_local_once(move || {
        if let Some(me) = me.upgrade() {
            me.desk(|desk| {
                if desk.number() == number {
                    desk.put_away();
                }
            });
        }
    });
}
