//! The tools beside the page as GTK widgets: a few buttons in the header bar, the page's number and
//! the size at the foot, and the bar of a task between the header and the page. What stands where,
//! what is lit and what a typed page means are `viewer_host::tools`'s (ADRs 10757, 11164).
//!
//! **The room is there from the start and the widgets come after page one** (`CLAUDE.md` section 2,
//! "Nothing eager"): the header bar and the foot are as tall without them as with them, so the page
//! is not drawn twice for their sake.
//!
//! **A command that can do nothing now is faint and can still be pressed**, and then says why, as
//! the menus' entries do ([`super::commands`]).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, pango};
use pdf_render::{Path, PathCommand};
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::picture::PictureSize;
use viewer_host::tools::{self, Aim, Form, Look, Place, TASKS};

use super::commands::{accelerator, item, tick_as_it_opens};
use super::input::SYSTEM;
use super::ribbon::RibbonWidgets;
use super::{Host, with};

/// The action group the choice of a task and of a size live in, inserted on the window.
pub(super) const TOOL_ACTIONS: &str = "tools";

/// The room at each end of a bar, in logical pixels.
pub(super) const MARGIN: i32 = 6;

/// The height of the foot and of a task's bar, in logical pixels: a button of Adwaita's and the
/// room around it.
const BAR_HEIGHT: i32 = 42;

/// What the style sheet below names. A shade alone does not tell every eye that a tool is on, so a
/// line stands under it too.
const STYLE: &str = "\
    .quorra-tool { min-height: 24px; min-width: 24px; padding: 4px 6px; }\
    menubutton.quorra-tool { padding: 0; }\
    menubutton.quorra-tool > button { min-height: 24px; min-width: 24px; padding: 4px 6px; }\
    .quorra-tool:checked { box-shadow: inset 0 -3px currentColor; }\
    .quorra-tool.quorra-faint { opacity: 0.45; }\
    .quorra-act { min-height: 24px; min-width: 0; padding: 0 6px; }\
    .quorra-tab { min-height: 24px; padding: 4px 10px; border-radius: 6px 6px 0 0; }\
    .quorra-tab:checked { box-shadow: inset 0 -3px currentColor; font-weight: bold; }\
    .quorra-words { font-size: 0.92em; }\
    .quorra-group, .quorra-group > button { font-size: 0.86em; min-height: 0; padding: 0 4px; }\
    .quorra-over { box-shadow: 0 3px 6px alpha(black, 0.4); }";

/// The entry of [`ENTRIES`] at `index` as a button.
#[derive(Clone, Debug)]
pub(super) struct Lamp {
    pub(super) index: usize,
    pub(super) button: gtk4::Button,
}

/// One place of a task's bar, with the width it asks for.
#[derive(Clone, Debug)]
struct Stand {
    place: Place,
    widget: Option<gtk4::Widget>,
}

/// An entry a person types into, and what it last showed: what differs from that is being typed.
#[derive(Clone, Debug)]
struct Typed {
    entry: gtk4::Entry,
    tip: &'static str,
    shown: Rc<RefCell<String>>,
}

impl Typed {
    fn new(name: &str, tip: &'static str, characters: i32) -> Self {
        let entry = gtk4::Entry::new();
        entry.set_width_chars(characters);
        entry.set_max_width_chars(characters);
        entry.set_tooltip_text(Some(tip));
        entry.set_valign(gtk4::Align::Center);
        entry.update_property(&[gtk4::accessible::Property::Label(name)]);
        Self {
            entry,
            tip,
            shown: Rc::default(),
        }
    }

    /// `shown` now, and no refusal, unless a person is typing in it.
    fn show(&self, shown: &str) {
        let typing = has_the_keyboard(&self.entry) && self.entry.text() != *self.shown.borrow();
        shown.clone_into(&mut self.shown.borrow_mut());
        if !typing {
            self.restore();
        }
    }

    /// What it showed last, in place of what was typed.
    fn restore(&self) {
        let shown = self.shown.borrow().clone();
        if self.entry.text() != shown {
            self.entry.set_text(&shown);
        }
        self.entry.remove_css_class("error");
        self.entry.set_secondary_icon_name(None);
        self.entry.set_tooltip_text(Some(self.tip));
        self.entry.reset_state(gtk4::AccessibleState::Invalid);
    }

    /// What was typed stays, to be mended rather than typed again, with the reason it was refused
    /// (ADR 10757).
    fn refuse(&self, said: &str) {
        self.entry.add_css_class("error");
        self.entry
            .set_secondary_icon_name(Some("dialog-warning-symbolic"));
        self.entry
            .set_icon_tooltip_text(gtk4::EntryIconPosition::Secondary, Some(said));
        self.entry.set_tooltip_text(Some(said));
        self.entry.update_state(&[gtk4::accessible::State::Invalid(
            gtk4::AccessibleInvalidState::True,
        )]);
        self.entry.select_region(0, -1);
    }
}

/// Whether `entry` has the keyboard: the text inside it, which GTK gives the focus to.
fn has_the_keyboard(entry: &gtk4::Entry) -> bool {
    entry.state_flags().contains(gtk4::StateFlags::FOCUS_WITHIN)
}

/// What is there once page one is on the screen.
#[derive(Clone, Debug)]
pub(super) struct Filled {
    lamps: Vec<Lamp>,
    /// The entries whose button is there while words are marked, and not otherwise.
    for_marked_words: Vec<usize>,
    page: Typed,
    of: gtk4::Label,
    size: Typed,
    task: gtk4::MenuButton,
    hand: gtk4::Button,
    hand_child: gtk4::Box,
    actions: gio::SimpleActionGroup,
    /// What both forms of the tools show, with its place in each.
    shared: Vec<Shared>,
}

/// A field, or the tool in the hand, which both forms have: one widget that stands in whichever is
/// shown, so that what a person has typed in it is there after a change of form.
#[derive(Clone, Debug)]
struct Shared {
    place: Place,
    widget: gtk4::Widget,
    /// What holds it in the small form.
    home: gtk4::Box,
}

/// A box that holds one shared widget, or none.
pub(super) fn stand_for_one() -> gtk4::Box {
    let stand = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    stand.set_valign(gtk4::Align::Center);
    stand
}

/// The rooms the tools stand in, and the tools once they are there.
#[derive(Clone, Debug)]
pub(super) struct ToolWidgets {
    /// At the start of the header bar, and at its end before the menus.
    pub(super) start: gtk4::Box,
    pub(super) end: gtk4::Box,
    /// At the two ends of the foot, around the window's sentence.
    pub(super) foot_start: gtk4::Box,
    pub(super) foot_end: gtk4::Box,
    /// The foot's things in their order, each with the width it asks for.
    foot: RefCell<Vec<Stand>>,
    /// The bar of the task, with its line beneath.
    pub(super) bar: gtk4::Box,
    /// What the bar's things stand in, laid over a ground that is as wide as the window and asks
    /// for no width itself, so that a full bar makes no window wider.
    held: gtk4::Box,
    ground: gtk4::DrawingArea,
    filled: RefCell<Option<Filled>>,
    /// The tools in their large form, empty until a person chooses it.
    pub(super) ribbon: RibbonWidgets,
    /// The form they have.
    form: Cell<Form>,
    /// The bar's own things, its *more*, and the task they are of.
    stands: RefCell<Vec<Stand>>,
    lamps: RefCell<Vec<Lamp>>,
    more: RefCell<Option<gtk4::MenuButton>>,
    task: Cell<Option<viewer_host::menu::Task>>,
    /// What was last shown.
    look: RefCell<Option<Look>>,
}

impl ToolWidgets {
    /// The rooms, empty.
    pub(super) fn new() -> Self {
        let line = || gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        let (foot_start, foot_end) = (line(), line());
        for foot in [&foot_start, &foot_end] {
            foot.set_size_request(-1, BAR_HEIGHT);
            foot.set_margin_start(6);
            foot.set_margin_end(6);
        }
        let held = line();
        held.set_halign(gtk4::Align::Start);
        held.set_valign(gtk4::Align::Center);
        held.set_margin_start(6);
        held.set_margin_end(6);
        let ground = gtk4::DrawingArea::new();
        ground.set_hexpand(true);
        ground.set_content_height(BAR_HEIGHT);
        let over = gtk4::Overlay::new();
        over.set_child(Some(&ground));
        over.add_overlay(&held);
        over.set_overflow(gtk4::Overflow::Hidden);
        let bar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        bar.append(&over);
        bar.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        bar.set_valign(gtk4::Align::Start);
        // It may lie over the page, so it has the window's own ground.
        bar.add_css_class("background");
        bar.set_visible(false);
        Self {
            start: line(),
            end: line(),
            foot_start,
            foot_end,
            foot: RefCell::default(),
            bar,
            held,
            ground,
            filled: RefCell::default(),
            ribbon: RibbonWidgets::new(),
            form: Cell::default(),
            stands: RefCell::default(),
            lamps: RefCell::default(),
            more: RefCell::default(),
            task: Cell::default(),
            look: RefCell::default(),
        }
    }

    /// Whether the tools are there.
    #[cfg(test)]
    pub(super) fn is_filled(&self) -> bool {
        self.filled.borrow().is_some()
    }

    /// The task whose bar or tab was last shown.
    pub(super) fn shown_task(&self) -> Option<viewer_host::menu::Task> {
        self.look.borrow().as_ref().map(|look| look.task)
    }

    /// Every button that is a command and is there now, in the bar or behind its *more*, with the command's name.
    #[cfg(test)]
    pub(super) fn buttons(&self) -> Vec<(&'static str, gtk4::Button)> {
        let fixed = self.filled.borrow();
        let fixed = fixed
            .iter()
            .flat_map(|filled| filled.lamps.clone())
            .filter(|lamp| lamp.button.get_visible());
        fixed
            .chain(self.lamps.borrow().clone())
            .map(|lamp| (ENTRIES[lamp.index].label, lamp.button))
            .collect()
    }

    /// The page's entry.
    #[cfg(test)]
    pub(super) fn page_entry(&self) -> Option<gtk4::Entry> {
        self.filled
            .borrow()
            .as_ref()
            .map(|filled| filled.page.entry.clone())
    }

    /// Shown or hidden as §12.2's `/HideToolbar` and the person's own *Tool Bar* ask.
    pub(super) fn set_visible(&self, visible: bool) {
        let small = visible && self.form.get() == Form::Small;
        for room in [&self.start, &self.end, &self.foot_start, &self.foot_end] {
            room.set_visible(small);
        }
        let read = viewer_host::menu::Task::Read;
        self.bar
            .set_visible(small && self.task.get().is_some_and(|task| task != read));
        self.ribbon
            .set_visible(visible && self.form.get() == Form::Large);
    }

    /// How tall the bar is in logical pixels, or will be once it is laid out.
    pub(super) fn bar_height(&self) -> i32 {
        self.bar.height().max(BAR_HEIGHT.saturating_add(1))
    }

    /// Which things of the foot a window this many logical pixels wide has room for. What it has not
    /// stands in the header bar's menus, which hold every command. The words of the button for a
    /// command are given up before the window's sentence is.
    fn fit_the_foot(&self, width: i32) {
        /// The two ends' margins, and a button that comes while words are marked.
        const KEPT: i32 = 24 + 40;
        /// What the window's sentence is left.
        const SENTENCE: i32 = 200;
        let stands = self.foot.borrow();
        let words = |place: Place| matches!(place, Place::Command(index) if !tools::stands_without_words(&ENTRIES[index]));
        let gap = self.foot_start.spacing();
        let widths: Vec<i32> = stands
            .iter()
            .map(|stand| {
                let Some(widget) = &stand.widget else {
                    return 0;
                };
                // A hidden widget asks for nothing, so each is asked while it is shown.
                widget.set_visible(true);
                let (_, natural, _, _) = widget.measure(gtk4::Orientation::Horizontal, -1);
                let sentence = if words(stand.place) { SENTENCE } else { 0 };
                natural.saturating_add(gap).saturating_add(sentence)
            })
            .collect();
        let places: Vec<Place> = stands.iter().map(|stand| stand.place).collect();
        let stays = tools::fit(&places, &widths, width.saturating_sub(KEPT), 0);
        for (stand, stays) in stands.iter().zip(stays) {
            if let Some(widget) = &stand.widget {
                widget.set_visible(stays);
            }
        }
    }

    /// Which things of the bar its width has room for; the rest go behind *more*.
    fn fit(&self) {
        let stands = self.stands.borrow();
        let Some(more) = self.more.borrow().clone() else {
            return;
        };
        let gap = self.held.spacing();
        let wide = |widget: &gtk4::Widget| {
            // A hidden widget asks for nothing, so each is asked while it is shown.
            widget.set_visible(true);
            let (_, natural, _, _) = widget.measure(gtk4::Orientation::Horizontal, -1);
            natural.saturating_add(gap)
        };
        let widths: Vec<i32> = stands
            .iter()
            .map(|stand| stand.widget.as_ref().map_or(0, wide))
            .collect();
        let more_wide = wide(more.upcast_ref());
        let behind = self
            .task
            .get()
            .is_some_and(|task| !tools::bar(SYSTEM, task).behind.is_empty());
        let room = self.ground.width().saturating_sub(12);
        let (room, more_wide) = if behind {
            (room.saturating_sub(more_wide), 0)
        } else {
            (room, more_wide)
        };
        let places: Vec<Place> = stands.iter().map(|stand| stand.place).collect();
        let stays = tools::fit(&places, &widths, room, more_wide);
        let mut hidden = Vec::new();
        for (stand, stays) in stands.iter().zip(stays) {
            if let Some(widget) = &stand.widget {
                widget.set_visible(stays);
            }
            if !stays {
                hidden.push(stand.place);
            }
        }
        let mut menu = Vec::new();
        menu.extend(hidden.iter().copied().filter(|place| *place != Place::Line));
        if let (true, Some(task)) = (behind, self.task.get()) {
            menu.push(Place::Line);
            menu.extend(tools::bar(SYSTEM, task).behind);
        }
        more.set_visible(!menu.is_empty());
        more.set_menu_model(Some(&menu_of(&menu)));
    }
}

/// The picture of the command called `label` at `size`, drawn in the colour of the words around it.
pub(super) fn picture(label: &'static str, size: PictureSize) -> Option<gtk4::DrawingArea> {
    let area = gtk4::DrawingArea::new();
    let mirrored = area.direction() == gtk4::TextDirection::Rtl;
    let shapes = viewer_host::picture::picture(label)?.shapes(size, mirrored);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the side of a small square in whole logical pixels"
    )]
    let extent = size.extent() as i32;
    area.set_content_width(extent);
    area.set_content_height(extent);
    area.set_valign(gtk4::Align::Center);
    area.set_halign(gtk4::Align::Center);
    // Its button says what it is.
    area.set_accessible_role(gtk4::AccessibleRole::Presentation);
    area.set_draw_func(move |area, cr, _, _| {
        let words = area.color();
        fill(cr, &shapes.ink, words);
        if let Some(red) = &shapes.destructive {
            // A light red where the words are light, as faint as they are.
            let light = words.red() + words.green() + words.blue() > 1.5;
            let (red_part, rest) = if light { (1.0, 0.4) } else { (0.77, 0.08) };
            fill(cr, red, gdk::RGBA::new(red_part, rest, rest, words.alpha()));
        }
    });
    Some(area)
}

/// Fills `path` in `colour`, whatever size and scale the toolkit has set `cr` up for.
fn fill(cr: &gtk4::cairo::Context, path: &Path, colour: gdk::RGBA) {
    let at = |point: pdf_render::Point| (f64::from(point.x), f64::from(point.y));
    for command in path.commands() {
        match *command {
            PathCommand::MoveTo(to) => cr.move_to(at(to).0, at(to).1),
            PathCommand::LineTo(to) => cr.line_to(at(to).0, at(to).1),
            PathCommand::CurveTo(a, b, to) => {
                let (a, b, to) = (at(a), at(b), at(to));
                cr.curve_to(a.0, a.1, b.0, b.1, to.0, to.1);
            }
            PathCommand::Close => cr.close_path(),
        }
    }
    cr.set_source_rgba(
        f64::from(colour.red()),
        f64::from(colour.green()),
        f64::from(colour.blue()),
        f64::from(colour.alpha()),
    );
    if let Err(error) = cr.fill() {
        viewer_host::say!("note: cannot draw the picture of a button: {error}");
    }
}

/// The picture and the words of `entry` as a button shows them, `words` where it must have them.
fn face(entry: &Entry, words: bool) -> gtk4::Box {
    face_of(entry.label, words || !tools::stands_without_words(entry))
}

/// The picture called `label` and beside it that name, `words` where it is wanted; the name alone
/// where there is no picture.
pub(super) fn face_of(label: &'static str, words: bool) -> gtk4::Box {
    let face = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let picture = picture(label, PictureSize::Row);
    if let Some(picture) = &picture {
        face.append(picture);
    }
    if words || picture.is_none() {
        face.append(&gtk4::Label::new(Some(label)));
    }
    face
}

/// What a button's tooltip says: its name and its key, and beneath them `about`.
pub(super) fn tip(entry: &Entry, about: &str) -> String {
    let chord = accelerator(entry)
        .and_then(gtk4::accelerator_parse)
        .map(|(key, held)| gtk4::accelerator_get_label(key, held));
    match chord {
        Some(chord) => format!("{} ({chord})\n{about}", entry.label),
        None => format!("{}\n{about}", entry.label),
    }
}

/// `places` as a menu whose entries are the command menus' own actions.
pub(super) fn menu_of(places: &[Place]) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    for place in places {
        match place {
            Place::Command(index) => {
                section.append_item(&item(*index, &ENTRIES[*index]));
            }
            Place::Menu(inner) => section.append_submenu(Some(inner.label), &submenu(inner)),
            Place::Line if section.n_items() > 0 => {
                menu.append_section(None, &section);
                section = gio::Menu::new();
            }
            _ => {}
        }
    }
    if section.n_items() > 0 {
        menu.append_section(None, &section);
    }
    menu
}

/// The entries inside `inner`.
pub(super) fn submenu(inner: &'static viewer_host::menu::Submenu) -> gio::Menu {
    let menu = gio::Menu::new();
    for (index, entry) in ENTRIES.iter().enumerate() {
        if entry.within == Some(inner) {
            menu.append_item(&item(index, entry));
        }
    }
    menu
}

/// Puts the style sheet of the tools on the display.
fn style() {
    if let Some(display) = gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(STYLE);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Things made for the tools, each reaching the host through `me`.
pub(super) struct Maker<'a> {
    pub(super) me: &'a Weak<RefCell<Host>>,
    pub(super) lamps: Vec<Lamp>,
}

impl Maker<'_> {
    /// The button of the entry at `index` as the small form has it.
    pub(super) fn button(&mut self, index: usize) -> gtk4::Button {
        self.dressed(index, &face(&ENTRIES[index], false))
    }

    /// The button of the entry at `index`, showing `face`.
    pub(super) fn dressed(&mut self, index: usize, face: &gtk4::Box) -> gtk4::Button {
        let entry = &ENTRIES[index];
        let button = gtk4::Button::new();
        button.set_child(Some(face));
        button.add_css_class("flat");
        button.add_css_class("quorra-tool");
        button.set_valign(gtk4::Align::Center);
        // A press of a tool leaves the keyboard with the page.
        button.set_focus_on_click(false);
        button.set_tooltip_text(Some(&tip(entry, entry.tip)));
        button.update_property(&[
            gtk4::accessible::Property::Label(entry.label),
            gtk4::accessible::Property::Description(entry.tip),
        ]);
        let listener = self.me.clone();
        button.connect_clicked(move |_| {
            with(&listener, |host| host.choose_command(index));
        });
        if entry.label == "Text Box" {
            // Its first press took the tool up or put it down; the second keeps it in the hand, and
            // is no press of the button's own.
            let twice = gtk4::GestureClick::new();
            twice.set_propagation_phase(gtk4::PropagationPhase::Capture);
            let listener = self.me.clone();
            twice.connect_pressed(move |gesture, presses, _, _| {
                if presses == 2 {
                    gesture.set_state(gtk4::EventSequenceState::Claimed);
                    with(&listener, |host| host.keep_the_tool(index));
                }
            });
            button.add_controller(twice);
        }
        self.lamps.push(Lamp {
            index,
            button: button.clone(),
        });
        button
    }

    /// The commands of `places` as buttons at the end of `into` that are not to be seen yet.
    fn hidden(&mut self, places: &[Place], into: &gtk4::Box) -> Vec<usize> {
        let mut entries = Vec::new();
        for place in places {
            if let Place::Command(index) = *place {
                let button = self.button(index);
                button.set_visible(false);
                into.append(&button);
                entries.push(index);
            }
        }
        entries
    }
}

/// A button that opens a menu, called `name` for who cannot see it.
pub(super) fn opens(name: &str, tip: &str, menu: &gio::Menu) -> gtk4::MenuButton {
    let button = gtk4::MenuButton::new();
    button.set_menu_model(Some(menu));
    button.set_tooltip_text(Some(tip));
    button.set_valign(gtk4::Align::Center);
    button.set_has_frame(false);
    button.set_focus_on_click(false);
    button.update_property(&[gtk4::accessible::Property::Label(name)]);
    button
}

/// The sizes to choose from.
fn sizes_menu() -> gio::Menu {
    let sizes = gio::Menu::new();
    for (at, (label, _)) in tools::SIZES.iter().enumerate() {
        sizes.append(Some(label), Some(&format!("{TOOL_ACTIONS}.size({at})")));
    }
    sizes
}

/// The tasks the row has a bar for.
fn tasks_menu() -> gio::Menu {
    let tasks = gio::Menu::new();
    for (at, task) in TASKS.iter().enumerate() {
        let action = format!("{TOOL_ACTIONS}.task({at})");
        tasks.append(Some(task.title()), Some(&action));
    }
    tasks
}

/// The field of the page's number with how many there are beside it.
fn the_page(entry: &gtk4::Entry, of: &gtk4::Label) -> gtk4::Box {
    let field = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    field.append(entry);
    field.append(of);
    field
}

/// The field of the size with its list beside it.
fn the_size(entry: &gtk4::Entry) -> gtk4::Box {
    let linked = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    linked.add_css_class("linked");
    linked.set_valign(gtk4::Align::Center);
    linked.append(entry);
    let choice = opens("Choose a Size", tools::SIZE_TIP, &sizes_menu());
    choice.set_has_frame(true);
    linked.append(&choice);
    linked
}

/// The line between two groups of the row.
fn a_line() -> gtk4::Separator {
    let line = gtk4::Separator::new(gtk4::Orientation::Vertical);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    line
}

/// Has the foot show what its window has room for, now and whenever that changes.
fn fit_the_foot_to_its_window(widgets: &ToolWidgets, me: &Weak<RefCell<Host>>) {
    let listener = me.clone();
    let foot_fits = move |room: &gtk4::Adjustment| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a window's width in logical pixels, which GTK measures in i32"
        )]
        let width = room.page_size() as i32;
        let listener = listener.clone();
        glib::idle_add_local_once(move || {
            with(&listener, |host| host.ui.tools.fit_the_foot(width));
        });
    };
    let room = widgets
        .foot_start
        .ancestor(gtk4::ScrolledWindow::static_type())
        .and_downcast::<gtk4::ScrolledWindow>()
        .map(|foot| foot.hadjustment());
    if let Some(room) = room {
        foot_fits(&room);
        room.connect_page_size_notify(foot_fits);
    }
}

impl Host {
    /// Puts the tools into their rooms, once: when page one is on the screen.
    pub(super) fn furnish_the_tools(&mut self) {
        if self.ui.tools.filled.borrow().is_some() {
            return;
        }
        style();
        let actions = self.tool_actions();
        self.ui
            .window
            .insert_action_group(TOOL_ACTIONS, Some(&actions));
        let me = self.me.clone();
        let page = Typed::new("Page", tools::PAGE_TIP, 5);
        EntryExt::set_alignment(&page.entry, 0.5);
        let size = Typed::new("Size", tools::SIZE_TIP, 14);
        for (typed, is_page) in [(&page, true), (&size, false)] {
            self.listen_to_the_entry(typed, is_page);
        }
        let hand_child = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        let filled = Filled {
            lamps: Vec::new(),
            for_marked_words: Vec::new(),
            page,
            of: gtk4::Label::new(None),
            size,
            task: opens("Tools", tools::TASK_TIP, &tasks_menu()),
            hand: gtk4::Button::builder()
                .child(&hand_child)
                .css_classes(["flat", "quorra-tool"])
                .valign(gtk4::Align::Center)
                .focus_on_click(false)
                .visible(false)
                .build(),
            hand_child,
            actions,
            shared: Vec::new(),
        };
        // Beside the levels' menu, which has one.
        filled.task.set_has_frame(true);
        let listener = me.clone();
        filled.hand.connect_clicked(move |_| {
            with(&listener, Self::put_the_tool_down);
        });
        let mut maker = Maker {
            me: &me,
            lamps: Vec::new(),
        };
        let widgets = &self.ui.tools;
        let layout = tools::layout(SYSTEM);
        let mut shared = Vec::new();
        let mut foot = Vec::new();
        let mut share = |place: Place, widget: &gtk4::Widget, into: &gtk4::Box| {
            let home = stand_for_one();
            home.append(widget);
            into.append(&home);
            shared.push(Shared {
                place,
                widget: widget.clone(),
                home,
            });
        };
        for (places, start, end) in [
            (layout.row, &widgets.start, &widgets.end),
            (layout.foot, &widgets.foot_start, &widgets.foot_end),
        ] {
            let mut into = start;
            for place in places {
                match place {
                    Place::Space => into = end,
                    Place::Command(index) => into.append(&maker.button(index)),
                    Place::Page => {
                        let field = the_page(&filled.page.entry, &filled.of);
                        share(place, field.upcast_ref(), into);
                    }
                    Place::Size => {
                        share(place, the_size(&filled.size.entry).upcast_ref(), into);
                    }
                    Place::Task => into.append(&filled.task),
                    Place::Hand => share(place, filled.hand.upcast_ref(), into),
                    Place::Line => into.append(&a_line()),
                    Place::Menu(_) | Place::File | Place::Tabs | Place::Search => {}
                }
                if [&widgets.foot_start, &widgets.foot_end].contains(&into) {
                    let widget = (place != Place::Space).then(|| into.last_child()).flatten();
                    foot.push(Stand { place, widget });
                }
            }
        }
        *widgets.foot.borrow_mut() = foot;
        let for_marked_words = maker.hidden(&layout.for_marked_words, &widgets.foot_start);
        *widgets.filled.borrow_mut() = Some(Filled {
            lamps: maker.lamps,
            for_marked_words,
            shared,
            ..filled
        });
        fit_the_foot_to_its_window(widgets, &me);
        let listener = me;
        widgets.ground.connect_resize(move |_, _, _| {
            // Off the allocation this is said in: what does not fit is hidden, which asks for
            // another.
            let listener = listener.clone();
            glib::idle_add_local_once(move || with(&listener, |host| host.ui.tools.fit()));
        });
        self.show_the_tools();
    }

    /// The choice of a task, ticked where it stands, and of a size.
    fn tool_actions(&self) -> gio::SimpleActionGroup {
        let actions = gio::SimpleActionGroup::new();
        let which = |chosen: Option<&glib::Variant>| {
            let at = chosen.and_then(glib::Variant::get::<i32>)?;
            usize::try_from(at).ok()
        };
        let task =
            gio::SimpleAction::new_stateful("task", Some(glib::VariantTy::INT32), &0.to_variant());
        let listener = self.me.clone();
        task.connect_activate(move |_, chosen| {
            if let Some(task) = which(chosen).and_then(|at| TASKS.get(at)) {
                with(&listener, |host| host.state.tools.task = *task);
            }
        });
        actions.add_action(&task);
        let tab = gio::SimpleAction::new("tab", Some(glib::VariantTy::INT32));
        let listener = self.me.clone();
        tab.connect_activate(move |_, chosen| {
            let tab = which(chosen).and_then(|at| viewer_host::ribbon::tabs().nth(at));
            if let Some(task) = tab {
                with(&listener, |host| host.press_the_tab(task));
            }
        });
        actions.add_action(&tab);
        let size = gio::SimpleAction::new("size", Some(glib::VariantTy::INT32));
        let listener = self.me.clone();
        size.connect_activate(move |_, chosen| {
            if let Some((label, _)) = which(chosen).and_then(|at| tools::SIZES.get(at)) {
                with(&listener, |host| host.take_typed(false, label));
            }
        });
        actions.add_action(&size);
        actions
    }

    /// Enter takes what is typed; Escape, and the keyboard leaving, bring back what was shown.
    fn listen_to_the_entry(&self, typed: &Typed, page: bool) {
        let listener = self.me.clone();
        typed.entry.connect_activate(move |entry| {
            let wanted = entry.text();
            with(&listener, |host| host.take_typed(page, &wanted));
        });
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let listener = self.me.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            with(&listener, |host| {
                host.ui.page_area.grab_focus();
            });
            glib::Propagation::Stop
        });
        typed.entry.add_controller(keys);
        let focus = gtk4::EventControllerFocus::new();
        let entry = typed.entry.clone();
        let changed = Rc::new(Cell::new(false));
        let telling = Rc::clone(&changed);
        entry.connect_changed(move |_| telling.set(true));
        focus.connect_enter(move |_| {
            // After the press that brought the keyboard here, which would put the cursor in the
            // middle of the old number: whoever comes here comes to type another. A digit typed
            // before this runs stands, or the next one would take its place (ADR 11457).
            let (entry, changed) = (entry.clone(), Rc::clone(&changed));
            changed.set(false);
            glib::idle_add_local_once(move || {
                if !changed.get() {
                    entry.select_region(0, -1);
                }
            });
        });
        let left = typed.clone();
        focus.connect_leave(move |_| {
            let left = left.clone();
            glib::idle_add_local_once(move || {
                if !has_the_keyboard(&left.entry) {
                    left.restore();
                }
            });
        });
        typed.entry.add_controller(focus);
    }

    /// A person typed `wanted` for the page, or for the size, or chose it from the list.
    pub(super) fn take_typed(&mut self, page: bool, wanted: &str) {
        let meant = if page {
            tools::page_typed(&self.state.viewer, wanted)
        } else {
            tools::size_typed(wanted)
        };
        match meant {
            Ok(command) => {
                self.ui.page_area.grab_focus();
                self.press_a_tool(command);
            }
            Err(said) => {
                self.say(&said);
                let filled = self.ui.tools.filled.borrow();
                if let Some(filled) = filled.as_ref() {
                    let typed = if page { &filled.page } else { &filled.size };
                    typed.refuse(&said);
                }
            }
        }
    }

    /// The keyboard goes into the page's field, in whichever form the tools have; tools that were hidden
    /// come back, since a number typed where nobody sees it is no way to a page.
    pub(super) fn type_a_page(&mut self) {
        self.state.tools.hidden = false;
        self.show_the_tools();
        self.refresh_chrome();
        let entry = {
            let filled = self.ui.tools.filled.borrow();
            filled.as_ref().map(|filled| filled.page.entry.clone())
        };
        if !entry.is_some_and(|entry| entry.is_mapped() && entry.grab_focus()) {
            self.say(tools::NO_PAGE_FIELD);
        }
    }

    /// A double click on the button of the entry at `index`: its tool stays in the hand after each
    /// use.
    fn keep_the_tool(&mut self, index: usize) {
        if !self.state.showing.annotating.is_armed() {
            self.choose_command(index);
        }
        tools::keep_in_the_hand(&mut self.state);
        if self.state.showing.annotating.is_armed() {
            self.say("The tool stays until you put it down with Escape.");
        }
    }

    /// The button that shows the tool in the hand was pressed.
    fn put_the_tool_down(&mut self) {
        if let Some(said) = tools::put_down(&mut self.state) {
            self.say(said);
            self.refresh_chrome();
        }
    }

    /// Shows in the tools what `viewer_host::tools` says of them now, touching a widget only where
    /// that has changed.
    pub(super) fn show_the_tools(&mut self) {
        let Some(filled) = self.ui.tools.filled.borrow().clone() else {
            return;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "device pixels for each logical one, a small number"
        )]
        let display = self.scale as f32;
        let panel = self.ui.split.start_child().is_some();
        let look = tools::look(&mut self.state, SYSTEM, display, panel);
        let before = self.ui.tools.look.replace(Some(look.clone()));
        if before.as_ref() == Some(&look) {
            return;
        }
        let form = before.as_ref().map(|look| look.form);
        if form != Some(look.form) {
            self.take_the_form(&filled, look.form);
        }
        match look.form {
            Form::Small => {
                let shown = before.as_ref().map(|look| (look.form, look.task));
                if shown != Some((look.form, look.task)) {
                    self.bring_the_bar(&filled, look.task);
                }
            }
            Form::Large => self.show_the_ribbon(before.as_ref(), &look),
        }
        let lamps = self.ui.tools.lamps.borrow().clone();
        let of_the_ribbon = self.ui.tools.ribbon.lamps();
        for lamp in filled.lamps.iter().chain(&lamps).chain(&of_the_ribbon) {
            if let Some(lit) = look.lit.iter().find(|lit| lit.entry == lamp.index) {
                light(&lamp.button, *lit, &look.steps);
            }
        }
        for lamp in &filled.lamps {
            if filled.for_marked_words.contains(&lamp.index) {
                let ready = look
                    .lit
                    .iter()
                    .any(|lit| lit.entry == lamp.index && lit.dimmed.is_none());
                lamp.button.set_visible(ready);
            }
        }
        if let Some(index) = look.apart {
            let entry = &ENTRIES[index];
            while let Some(old) = filled.hand_child.first_child() {
                filled.hand_child.remove(&old);
            }
            filled.hand_child.append(&face(entry, true));
            filled
                .hand
                .set_tooltip_text(Some(&format!("{}\nPuts this tool down.", entry.label)));
            filled
                .hand
                .update_property(&[gtk4::accessible::Property::Label(entry.label)]);
            filled
                .hand
                .set_state_flags(gtk4::StateFlags::CHECKED, false);
        }
        filled.hand.set_visible(look.apart.is_some());
        filled.page.show(&look.page.shown);
        filled.of.set_text(&look.page.beside);
        filled.size.show(&look.size.shown);
        if before.as_ref().map(|look| look.aim) != Some(look.aim) {
            self.shape_the_pointer();
        }
        if before.as_ref().map(|look| look.hidden) != Some(look.hidden) {
            self.apply_chrome();
        }
        // The words beside a field and the tool in the hand take room in the line of tabs.
        self.ui.tools.ribbon.fit();
        self.stand_the_line_beneath_the_bar();
    }

    /// The tools change to `form`: the fields move into it, and the other's rooms are empty.
    fn take_the_form(&self, filled: &Filled, form: Form) {
        let widgets = &self.ui.tools;
        widgets.form.set(form);
        if form == Form::Large {
            self.build_the_ribbon();
        }
        for shared in &filled.shared {
            let stand = match form {
                Form::Small => Some(shared.home.clone()),
                Form::Large => widgets.ribbon.stand_of(shared.place),
            };
            let Some(stand) = stand else {
                continue;
            };
            if shared.widget.parent().as_ref() != Some(stand.upcast_ref()) {
                if let Some(old) = shared.widget.parent().and_downcast::<gtk4::Box>() {
                    old.remove(&shared.widget);
                }
                stand.append(&shared.widget);
            }
        }
        widgets.set_visible(self.state.presenting.chrome().tool_bar && !self.state.tools.hidden);
    }

    /// The bar of `task` in place of the one that stands, and the choice saying so.
    fn bring_the_bar(&self, filled: &Filled, task: viewer_host::menu::Task) {
        let widgets = &self.ui.tools;
        widgets.task.set(Some(task));
        while let Some(old) = widgets.held.first_child() {
            widgets.held.remove(&old);
        }
        let mut maker = Maker {
            me: &self.me,
            lamps: Vec::new(),
        };
        let mut stands = Vec::new();
        for place in tools::bar(SYSTEM, task).shown {
            let widget: Option<gtk4::Widget> = match place {
                Place::Command(index) => Some(maker.button(index).upcast()),
                Place::Menu(menu) => {
                    let button = opens(menu.label, menu.tip, &submenu(menu));
                    tick_as_it_opens(&button, &self.me);
                    button.set_label(menu.label);
                    button.set_always_show_arrow(true);
                    Some(button.upcast())
                }
                Place::Line => Some(gtk4::Separator::new(gtk4::Orientation::Vertical).upcast()),
                _ => None,
            };
            if let Some(widget) = &widget {
                widgets.held.append(widget);
            }
            stands.push(Stand { place, widget });
        }
        let more = opens(
            "More Tools",
            "More Tools\nThe tools there is no room for here.",
            &gio::Menu::new(),
        );
        tick_as_it_opens(&more, &self.me);
        match picture(tools::MORE, PictureSize::Row) {
            Some(dots) => more.set_child(Some(&dots)),
            None => more.set_label("More Tools"),
        }
        widgets.held.append(&more);
        *widgets.stands.borrow_mut() = stands;
        *widgets.lamps.borrow_mut() = maker.lamps;
        *widgets.more.borrow_mut() = Some(more);
        filled.task.set_label(&format!("Tools: {}", task.title()));
        filled.task.set_always_show_arrow(true);
        if let Some(at) = TASKS
            .iter()
            .position(|known| *known == task)
            .and_then(|at| i32::try_from(at).ok())
        {
            filled.actions.change_action_state("task", &at.to_variant());
        }
        widgets.set_visible(self.state.presenting.chrome().tool_bar && !self.state.tools.hidden);
        widgets.fit();
    }

    /// The pointer over the page: the tool in the hand, whose press the page gets, and else what is
    /// under it (ADRs 2856, 10752).
    pub(super) fn shape_the_pointer(&self) {
        let look = self.ui.tools.look.borrow();
        self.ui
            .fixed
            .set_cursor_from_name(match look.as_ref().map(|look| look.aim) {
                Some(Aim::Point) => Some("crosshair"),
                Some(Aim::Thing) => Some("grab"),
                Some(Aim::Nothing) | None => match self.under {
                    viewer_host::Under::Link => Some("pointer"),
                    viewer_host::Under::Text => Some("text"),
                    viewer_host::Under::Nothing => None,
                },
            });
    }
}

/// `button` as `lit` says it stands.
fn light(button: &gtk4::Button, lit: tools::Lit, steps: &viewer_host::past::Steps) {
    let entry = &ENTRIES[lit.entry];
    if lit.on {
        button.set_state_flags(gtk4::StateFlags::CHECKED, false);
    } else {
        button.unset_state_flags(gtk4::StateFlags::CHECKED);
    }
    if lit.dimmed.is_some() {
        button.add_css_class("quorra-faint");
    } else {
        button.remove_css_class("quorra-faint");
    }
    let about = lit
        .dimmed
        .map_or_else(|| entry.tip_with(steps), std::borrow::Cow::Borrowed);
    button.set_tooltip_text(Some(&tip(entry, &about)));
    button.update_property(&[gtk4::accessible::Property::Description(&about)]);
    button.update_state(&[
        gtk4::accessible::State::Disabled(lit.dimmed.is_some()),
        gtk4::accessible::State::Pressed(if lit.on {
            gtk4::AccessibleTristate::True
        } else {
            gtk4::AccessibleTristate::False
        }),
    ]);
}

/// The window's sentence, between the two ends of the foot: on two lines where it has to, since the
/// fields leave a narrow window little of one.
pub(super) fn sentence() -> gtk4::Label {
    let status = gtk4::Label::new(None);
    status.set_xalign(0.0);
    status.set_hexpand(true);
    status.set_wrap(true);
    status.set_wrap_mode(pango::WrapMode::WordChar);
    status.set_lines(2);
    status.set_ellipsize(pango::EllipsizeMode::End);
    status.set_width_chars(1);
    status.set_margin_start(6);
    status.set_margin_end(6);
    status
}
