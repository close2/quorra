//! The tools in their large form as GTK widgets: a line of tabs beneath the header bar, and beneath
//! it the groups of the open tab. What stands where, what gives way in a narrow window and what a
//! key means are `viewer_host::ribbon`'s (ADRs 11127, 11188).
//!
//! **Nothing of it is made until a person chooses it, and then only the open tab** (`CLAUDE.md`
//! section 2, "Nothing eager").
//!
//! Each group is made in the three shapes a width can give it, one of which is shown: a widget says
//! how wide it is only while it is there, and what gives way depends on all three.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use viewer_host::menu::{ENTRIES, Task};
use viewer_host::picture::PictureSize;
use viewer_host::ribbon::{self, Group, Letters, Press, Reach, Shape, Step, Widths};
use viewer_host::tools::{self, Body, Form, Look, Place};

use super::commands::tick_as_it_opens;
use super::tools::{Lamp, MARGIN, Maker, face_of, menu_of, opens, picture, stand_for_one, submenu};
use super::{Host, with};

/// The room between two things of a line, and between two groups.
const GAP: i32 = 4;

/// How many small buttons stand over one another.
const ROWS: usize = 3;

/// A row of things over a ground that is as wide as the window and asks for no width itself, so
/// that a full ribbon makes no window wider; and over them the letters.
#[derive(Clone, Debug)]
struct Strip {
    over: gtk4::Overlay,
    ground: gtk4::DrawingArea,
    held: gtk4::Box,
    tips: gtk4::DrawingArea,
    /// Each thing that has a letter now, with it.
    letters: Rc<RefCell<Vec<(gtk4::Widget, char)>>>,
}

impl Strip {
    fn new(gap: i32) -> Self {
        let ground = gtk4::DrawingArea::new();
        ground.set_hexpand(true);
        let held = gtk4::Box::new(gtk4::Orientation::Horizontal, gap);
        held.set_margin_start(MARGIN);
        held.set_margin_end(MARGIN);
        let tips = gtk4::DrawingArea::new();
        tips.set_can_target(false);
        let letters: Rc<RefCell<Vec<(gtk4::Widget, char)>>> = Rc::default();
        let drawn = Rc::clone(&letters);
        tips.set_draw_func(move |area, cr, _, _| {
            if let Err(error) = draw_letters(area, cr, &drawn.borrow()) {
                viewer_host::say!("note: cannot draw the letters of the tools: {error}");
            }
        });
        let over = gtk4::Overlay::new();
        over.set_child(Some(&ground));
        over.add_overlay(&held);
        over.add_overlay(&tips);
        over.set_overflow(gtk4::Overflow::Hidden);
        Self {
            over,
            ground,
            held,
            tips,
            letters,
        }
    }

    fn room(&self) -> i32 {
        self.ground.width().saturating_sub(2 * MARGIN)
    }

    fn show_letters(&self, letters: Vec<(gtk4::Widget, char)>) {
        *self.letters.borrow_mut() = letters;
        self.tips.queue_draw();
    }
}

/// Each letter in a small sign over the thing it reaches, in the window's colours turned round, so
/// that it is no part of the button's own words.
fn draw_letters(
    area: &gtk4::DrawingArea,
    cr: &gtk4::cairo::Context,
    letters: &[(gtk4::Widget, char)],
) -> Result<(), gtk4::cairo::Error> {
    let words = area.color();
    let light = words.red() + words.green() + words.blue() > 1.5;
    let line = area
        .create_pango_layout(Some("X"))
        .pixel_size()
        .1
        .clamp(12, 60);
    let side = f64::from(line);
    cr.select_font_face(
        "sans",
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );
    cr.set_font_size(side * 0.68);
    for (widget, letter) in letters.iter().filter(|(widget, _)| widget.is_mapped()) {
        let Some(place) = widget.compute_bounds(area) else {
            continue;
        };
        let (x, y) = (f64::from(place.x()), f64::from(place.y()));
        let (wide, tall) = (f64::from(place.width()), f64::from(place.height()));
        // Beneath a tab's or a large picture's middle, and over a small button's picture.
        let middle = if tall > 2.0 * side || wide < 3.0 * side {
            x + wide / 2.0
        } else {
            x + side
        };
        let left = middle - side / 2.0;
        let top = (y + tall - side).min(y + side * 1.9);
        cr.rectangle(left, top, side, side);
        cr.set_source_rgb(
            f64::from(words.red()),
            f64::from(words.green()),
            f64::from(words.blue()),
        );
        cr.fill()?;
        let said = letter.to_string();
        let extents = cr.text_extents(&said)?;
        cr.move_to(
            left + (side - extents.width()) / 2.0 - extents.x_bearing(),
            top + (side - extents.height()) / 2.0 - extents.y_bearing(),
        );
        let turned = if light { 0.0 } else { 1.0 };
        cr.set_source_rgb(turned, turned, turned);
        cr.show_text(&said)?;
    }
    Ok(())
}

/// One place in the line of tabs.
#[derive(Clone, Debug)]
struct Stand {
    place: Place,
    widget: gtk4::Widget,
}

/// The line of tabs, and the body's rooms.
#[derive(Clone, Debug)]
struct Built {
    line: Strip,
    stands: Vec<Stand>,
    lamps: Vec<Lamp>,
    file: gtk4::MenuButton,
    tabs: gtk4::Box,
    each: Vec<(Task, gtk4::Button)>,
    one_tab: gtk4::MenuButton,
    search: gtk4::SearchEntry,
    /// The body with the line beneath it.
    body: gtk4::Box,
    strip: Strip,
    more: gtk4::MenuButton,
}

/// One group of the open tab, in each of the shapes it can have.
#[derive(Clone, Debug)]
struct Shown {
    group: Group,
    /// Holds all three, of which one is seen.
    all: gtk4::Box,
    large: gtk4::Widget,
    small: gtk4::Widget,
    one: gtk4::MenuButton,
    /// The buttons that open a menu, with what they stand for.
    menus: Vec<(Reach, gtk4::MenuButton)>,
    shape: Cell<Shape>,
}

/// The rooms of the ribbon, and the ribbon once a person has chosen it.
#[derive(Clone, Debug)]
pub(super) struct RibbonWidgets {
    /// Above everything beneath the header bar.
    pub(super) room: gtk4::Box,
    /// Over the page, for the body while it is folded and one of its tabs open.
    pub(super) over_the_page: gtk4::Box,
    built: RefCell<Option<Built>>,
    groups: RefCell<Vec<Shown>>,
    lamps: RefCell<Vec<Lamp>>,
}

impl RibbonWidgets {
    /// The rooms, empty.
    pub(super) fn new() -> Self {
        let room = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        room.set_visible(false);
        let over_the_page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        over_the_page.set_valign(gtk4::Align::Start);
        over_the_page.add_css_class("background");
        over_the_page.add_css_class("quorra-over");
        over_the_page.set_visible(false);
        Self {
            room,
            over_the_page,
            built: RefCell::default(),
            groups: RefCell::default(),
            lamps: RefCell::default(),
        }
    }

    /// Whether anything of it has been made.
    #[cfg(test)]
    pub(super) fn is_built(&self) -> bool {
        self.built.borrow().is_some()
    }

    /// The tabs, by their task.
    #[cfg(test)]
    pub(super) fn tabs(&self) -> Vec<(Task, gtk4::Button)> {
        let built = self.built.borrow();
        built.iter().flat_map(|built| built.each.clone()).collect()
    }

    /// The names of the groups and the shape each has.
    #[cfg(test)]
    pub(super) fn shapes(&self) -> Vec<(&'static str, Shape)> {
        let groups = self.groups.borrow();
        groups
            .iter()
            .map(|shown| (shown.group.name, shown.shape.get()))
            .collect()
    }

    /// The field in which a command is looked for, where the line has room for it.
    pub(super) fn search_in_sight(&self) -> Option<gtk4::SearchEntry> {
        let built = self.built.borrow();
        let search = built.as_ref().map(|built| built.search.clone());
        search.filter(WidgetExt::is_mapped)
    }

    /// Every button that is a command, in every shape.
    pub(super) fn lamps(&self) -> Vec<Lamp> {
        let built = self.built.borrow();
        let line = built.iter().flat_map(|built| built.lamps.clone());
        line.chain(self.lamps.borrow().iter().cloned()).collect()
    }

    /// Where the field or the button of `place` stands, which the other form has too.
    pub(super) fn stand_of(&self, place: Place) -> Option<gtk4::Box> {
        let built = self.built.borrow();
        let stand = built
            .as_ref()?
            .stands
            .iter()
            .find(|stand| stand.place == place)?;
        stand.widget.clone().downcast().ok()
    }

    /// Shown or hidden; hidden, it leaves nothing over the page either.
    pub(super) fn set_visible(&self, visible: bool) {
        self.room.set_visible(visible);
        if !visible {
            self.over_the_page.set_visible(false);
        }
    }

    /// What has room in the line and in the body, for the width they have.
    pub(super) fn fit(&self) {
        let Some(built) = self.built.borrow().clone() else {
            return;
        };
        if built.line.room() > 0 {
            fit_the_line(&built);
        }
        if built.strip.room() > 0 {
            self.fit_the_body(&built);
        }
    }

    fn fit_the_body(&self, built: &Built) {
        let groups = self.groups.borrow();
        let widths: Vec<Widths> = groups
            .iter()
            .map(|shown| {
                // The line at its end, and the room before it and after.
                let end = 3 * GAP;
                let wide = |widget: &gtk4::Widget| wide(widget).saturating_add(end);
                let one = wide(shown.one.upcast_ref());
                if !shown.group_in_sight() {
                    return Widths {
                        large: one,
                        small: one,
                        one,
                    };
                }
                Widths {
                    large: wide(&shown.large),
                    small: wide(&shown.small),
                    one,
                }
            })
            .collect();
        let more = wide(built.more.upcast_ref());
        let shapes = ribbon::fit(&widths, built.strip.room(), more);
        let mut behind = Vec::new();
        for (shown, shape) in groups.iter().zip(shapes) {
            shown.take(shape);
            if shape == Shape::More {
                if !behind.is_empty() {
                    behind.push(Place::Line);
                }
                behind.extend(shown.group.as_menu());
            }
        }
        built.more.set_visible(!behind.is_empty());
        built.more.set_menu_model(Some(&menu_of(&behind)));
        built.strip.tips.queue_draw();
    }
}

impl Shown {
    /// Whether anything of the group is more than seldom wanted; else it is one button in every
    /// shape.
    fn group_in_sight(&self) -> bool {
        !(self.group.large.is_empty() && self.group.small.is_empty())
    }

    /// One of the three is left to be seen. The one that stays is never hidden on the way, since
    /// GTK takes the keyboard from what is hidden.
    fn take(&self, shape: Shape) {
        self.shape.set(shape);
        self.all.set_visible(shape != Shape::More);
        let in_sight = self.group_in_sight();
        self.large.set_visible(in_sight && shape == Shape::Large);
        self.small.set_visible(in_sight && shape == Shape::Small);
        self.one.set_visible(!in_sight || shape == Shape::One);
    }
}

/// How wide `widget` would like to be, which it says only while it is there.
fn wide(widget: &gtk4::Widget) -> i32 {
    widget.set_visible(true);
    widget.measure(gtk4::Orientation::Horizontal, -1).1
}

/// How tall `widget` would like to be.
fn tall(widget: &gtk4::Widget) -> i32 {
    widget.measure(gtk4::Orientation::Vertical, -1).1
}

fn fit_the_line(built: &Built) {
    let mut one_tab = 0;
    let widths: Vec<i32> = built
        .stands
        .iter()
        .map(|stand| match stand.place {
            Place::Space => 0,
            Place::Tabs => {
                one_tab = wide(built.one_tab.upcast_ref()).saturating_add(GAP);
                wide(built.tabs.upcast_ref()).saturating_add(GAP)
            }
            _ => wide(&stand.widget).saturating_add(GAP),
        })
        .collect();
    let fitted = ribbon::fit_line(&widths, one_tab, built.line.room());
    built.tabs.set_visible(!fitted.one_tab);
    built.one_tab.set_visible(fitted.one_tab);
    let mut lost = Vec::new();
    for (stand, stays) in built.stands.iter().zip(fitted.stays) {
        stand.widget.set_visible(stays);
        if !stays {
            lost.push(stand.place);
        }
    }
    built
        .file
        .set_menu_model(Some(&menu_of(&ribbon::file_menu(&lost))));
    built.line.tips.queue_draw();
}

/// The button of a group that is one button: the picture of its first thing over its name.
fn one_button(group: &Group, me: &Weak<RefCell<Host>>) -> gtk4::MenuButton {
    let button = opens(
        group.name,
        &format!("{}\nOpens the rest of these tools.", group.name),
        &menu_of(&group.as_menu()),
    );
    let label = group.first().and_then(name_of).unwrap_or(group.name);
    button.set_child(Some(&tower(label, group.name)));
    button.set_always_show_arrow(true);
    button.set_valign(gtk4::Align::Start);
    button.add_css_class("quorra-tool");
    tick_as_it_opens(&button, me);
    button
}

/// What stands at `place` is called, where it is a command or a menu.
fn name_of(place: Place) -> Option<&'static str> {
    match place {
        Place::Command(index) => Some(ENTRIES[index].label),
        Place::Menu(menu) => Some(menu.label),
        _ => None,
    }
}

/// The large picture called `pictured`, and beneath it `words`.
fn tower(pictured: &'static str, words: &str) -> gtk4::Box {
    let tower = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    if let Some(picture) = picture(pictured, PictureSize::Ribbon) {
        tower.append(&picture);
    }
    let label = gtk4::Label::new(Some(&ribbon::in_two_lines(words)));
    label.set_justify(gtk4::Justification::Center);
    label.add_css_class("quorra-words");
    tower.append(&label);
    tower
}

/// The buttons of a group in one of its shapes.
struct Dressed {
    widget: gtk4::Widget,
    menus: Vec<(Reach, gtk4::MenuButton)>,
}

/// `group`, the one at `at` in its tab, with its large pictures or with small ones alone, over its
/// name, which opens what is seldom wanted.
fn dress(group: &Group, at: usize, shape: Shape, maker: &mut Maker<'_>) -> Dressed {
    let mut menus = Vec::new();
    let things = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
    let (large, small): (Vec<Place>, Vec<Place>) = if shape == Shape::Large {
        (group.large.clone(), group.small.clone())
    } else {
        let all = group.large.iter().chain(&group.small).copied();
        (Vec::new(), all.collect())
    };
    let me = maker.me;
    let mut button = |place: Place, face: &gtk4::Box| -> Option<gtk4::Widget> {
        match place {
            Place::Command(index) => Some(maker.dressed(index, face).upcast()),
            Place::Menu(menu) => {
                let button = opens(
                    menu.label,
                    &format!("{}\n{}", menu.label, menu.tip),
                    &submenu(menu),
                );
                button.set_child(Some(face));
                button.set_always_show_arrow(true);
                button.add_css_class("quorra-tool");
                tick_as_it_opens(&button, me);
                menus.push((Reach::Place(place), button.clone()));
                Some(button.upcast())
            }
            _ => None,
        }
    };
    for place in large {
        let Some(label) = name_of(place) else {
            continue;
        };
        if let Some(widget) = button(place, &tower(label, label)) {
            widget.set_valign(gtk4::Align::Start);
            things.append(&widget);
        }
    }
    for column in small.chunks(ROWS) {
        let stack = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        for place in column {
            let Some(label) = name_of(*place) else {
                continue;
            };
            let face = face_of(label, true);
            if let Some(widget) = button(*place, &face) {
                widget.set_halign(gtk4::Align::Fill);
                stack.append(&widget);
            }
        }
        things.append(&stack);
    }
    let whole = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    things.set_vexpand(true);
    whole.append(&things);
    if group.behind.is_empty() {
        let name = gtk4::Label::new(Some(group.name));
        name.add_css_class("quorra-group");
        // The group itself is called so.
        name.set_accessible_role(gtk4::AccessibleRole::Presentation);
        whole.append(&name);
    } else {
        let name = opens(
            &format!("More: {}", group.name),
            &format!("{}\nWhat is seldom wanted of these tools.", group.name),
            &menu_of(&group.behind),
        );
        name.set_label(group.name);
        name.set_always_show_arrow(true);
        name.set_halign(gtk4::Align::Center);
        name.add_css_class("quorra-group");
        tick_as_it_opens(&name, me);
        menus.push((Reach::Group(at), name.clone()));
        whole.append(&name);
    }
    Dressed {
        widget: whole.upcast(),
        menus,
    }
}

/// `group`, the one at `at` in its tab, in each of its shapes, with the line that parts it from the
/// next.
fn shown(group: Group, at: usize, maker: &mut Maker<'_>) -> Shown {
    let one = one_button(&group, maker.me);
    let in_sight = !(group.large.is_empty() && group.small.is_empty());
    let (large, small, menus) = if in_sight {
        let large = dress(&group, at, Shape::Large, maker);
        let small = dress(&group, at, Shape::Small, maker);
        let menus = large.menus.into_iter().chain(small.menus).collect();
        (large.widget, small.widget, menus)
    } else {
        // All of it is seldom wanted: one button says so in every width.
        let always = || gtk4::Box::new(gtk4::Orientation::Horizontal, 0).upcast();
        (always(), always(), Vec::new())
    };
    let all = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(GAP)
        .accessible_role(gtk4::AccessibleRole::Toolbar)
        .build();
    all.update_property(&[gtk4::accessible::Property::Label(group.name)]);
    for widget in [&large, &small, one.upcast_ref()] {
        all.append(widget);
    }
    all.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));
    Shown {
        group,
        all,
        large,
        small,
        one,
        menus,
        shape: Cell::new(Shape::Large),
    }
}

impl Host {
    /// Makes the line of tabs and the body's rooms, once: when a person first chooses this form.
    pub(super) fn build_the_ribbon(&self) {
        let widgets = &self.ui.tools.ribbon;
        if widgets.built.borrow().is_some() {
            return;
        }
        let line = Strip::new(GAP);
        line.held.set_valign(gtk4::Align::Center);
        let mut maker = Maker {
            me: &self.me,
            lamps: Vec::new(),
        };
        let file = opens(
            Task::File.title(),
            "File\nOpens, saves, prints and closes documents.",
            &menu_of(&ribbon::file_menu(&[])),
        );
        file.set_label(Task::File.title());
        file.set_always_show_arrow(true);
        tick_as_it_opens(&file, &self.me);
        let tabs = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .accessible_role(gtk4::AccessibleRole::TabList)
            .build();
        tabs.update_property(&[gtk4::accessible::Property::Label("Tools")]);
        let each: Vec<(Task, gtk4::Button)> = ribbon::tabs()
            .map(|task| (task, self.tab_button(task)))
            .collect();
        for (_, button) in &each {
            tabs.append(button);
        }
        tabs.add_controller(self.tab_keys());
        let choices = gio::Menu::new();
        for (at, (task, _)) in each.iter().enumerate() {
            let action = format!("{}.tab({at})", super::tools::TOOL_ACTIONS);
            choices.append(Some(task.title()), Some(&action));
        }
        let one_tab = opens("Tools", tools::TASK_TIP, &choices);
        one_tab.set_always_show_arrow(true);
        let search = self.search_field();
        let mut stands = Vec::new();
        for place in ribbon::line() {
            let widget: gtk4::Widget = match place {
                Place::File => file.clone().upcast(),
                Place::Command(index) => maker.button(index).upcast(),
                Place::Tabs => {
                    let both = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    both.append(&tabs);
                    both.append(&one_tab);
                    both.upcast()
                }
                Place::Space => {
                    let space = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    space.set_hexpand(true);
                    space.upcast()
                }
                Place::Search => search.clone().upcast(),
                Place::Page
                | Place::Size
                | Place::Hand
                | Place::Task
                | Place::Line
                | Place::Menu(_) => stand_for_one().upcast(),
            };
            line.held.append(&widget);
            stands.push(Stand { place, widget });
        }
        let strip = Strip::new(GAP);
        strip.held.set_valign(gtk4::Align::Fill);
        strip.held.set_margin_top(4);
        strip.held.add_controller(self.body_keys());
        let more = self.more_button();
        strip.held.append(&more);
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        body.append(&strip.over);
        body.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        widgets.room.append(&line.over);
        widgets.room.append(&body);
        fit_when_resized(&line.ground, &self.me);
        fit_when_resized(&strip.ground, &self.me);
        let lamps = maker.lamps;
        *widgets.built.borrow_mut() = Some(Built {
            line,
            stands,
            lamps,
            file,
            tabs,
            each,
            one_tab,
            search,
            body,
            strip,
            more,
        });
    }

    /// The button that stands for the groups there is no room for.
    fn more_button(&self) -> gtk4::MenuButton {
        let more = opens(
            "More Tools",
            "More Tools\nThe tools there is no room for here.",
            &gio::Menu::new(),
        );
        if let Some(dots) = picture(tools::MORE, PictureSize::Row) {
            more.set_child(Some(&dots));
        }
        tick_as_it_opens(&more, &self.me);
        more
    }

    /// The tab of `task`.
    fn tab_button(&self, task: Task) -> gtk4::Button {
        let button = gtk4::Button::builder()
            .label(task.title())
            .accessible_role(gtk4::AccessibleRole::Tab)
            .css_classes(["flat", "quorra-tab"])
            .focus_on_click(false)
            .tooltip_text(format!("{}\n{}", task.title(), ribbon::tab_tip(task)))
            .build();
        button.update_property(&[gtk4::accessible::Property::Label(task.title())]);
        let listener = self.me.clone();
        button.connect_clicked(move |_| {
            with(&listener, |host| host.press_the_tab(task));
        });
        button
    }

    /// A tab was pressed, or chosen from the button that stands for them all.
    pub(super) fn press_the_tab(&mut self, task: Task) {
        if let Some(said) = ribbon::tab_pressed(&mut self.state, task) {
            self.say(said);
        }
    }

    /// The arrows go from tab to tab, which opens as it is reached, and Down into the groups.
    fn tab_keys(&self) -> gtk4::EventControllerKey {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let listener = self.me.clone();
        keys.connect_key_pressed(move |controller, key, _, _| {
            let turned = controller
                .widget()
                .is_some_and(|tabs| tabs.direction() == gtk4::TextDirection::Rtl);
            let by = match key {
                gdk::Key::Left => Some(if turned { 1 } else { -1 }),
                gdk::Key::Right => Some(if turned { -1 } else { 1 }),
                gdk::Key::Home => Some(isize::MIN),
                gdk::Key::End => Some(isize::MAX),
                gdk::Key::Down => None,
                _ => return glib::Propagation::Proceed,
            };
            with(&listener, |host| match by {
                Some(by) => host.go_to_a_tab(by),
                None => host.go_into_the_body(),
            });
            glib::Propagation::Stop
        });
        keys
    }

    /// The tab `by` places on from the one that has the keyboard is opened and gets it.
    fn go_to_a_tab(&mut self, by: isize) {
        let Some(built) = self.ui.tools.ribbon.built.borrow().clone() else {
            return;
        };
        let last = built.each.len().saturating_sub(1);
        let at = built.each.iter().position(|(_, tab)| tab.has_focus());
        let to = at.unwrap_or_default().saturating_add_signed(by).min(last);
        if let Some((task, tab)) = built.each.get(to) {
            ribbon::tab_reached(&mut self.state, *task);
            tab.set_focusable(true);
            tab.grab_focus();
        }
    }

    /// The first thing of the body gets the keyboard.
    fn go_into_the_body(&mut self) {
        self.show_the_tools();
        let groups = self.ui.tools.ribbon.groups.borrow();
        for shown in groups.iter().filter(|shown| shown.all.is_mapped()) {
            if shown.all.child_focus(gtk4::DirectionType::TabForward) {
                return;
            }
        }
    }

    /// Tab goes from group to group and the arrows within one, as in every toolbar.
    fn body_keys(&self) -> gtk4::EventControllerKey {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let listener = self.me.clone();
        keys.connect_key_pressed(move |_, key, _, held| {
            use gtk4::DirectionType as To;
            let to = match key {
                gdk::Key::Left => To::Left,
                gdk::Key::Right => To::Right,
                gdk::Key::Up => To::Up,
                gdk::Key::Down => To::Down,
                gdk::Key::ISO_Left_Tab => To::TabBackward,
                gdk::Key::Tab if held.contains(gdk::ModifierType::SHIFT_MASK) => To::TabBackward,
                gdk::Key::Tab if !held.contains(gdk::ModifierType::CONTROL_MASK) => To::TabForward,
                _ => return glib::Propagation::Proceed,
            };
            with(&listener, |host| host.go_in_the_body(to));
            glib::Propagation::Stop
        });
        keys
    }

    fn go_in_the_body(&self, to: gtk4::DirectionType) {
        use gtk4::DirectionType as To;
        let Some(built) = self.ui.tools.ribbon.built.borrow().clone() else {
            return;
        };
        let groups = self.ui.tools.ribbon.groups.borrow();
        let there: Vec<gtk4::Widget> = groups
            .iter()
            .map(|shown| shown.all.clone().upcast())
            .chain([built.more.clone().upcast()])
            .filter(gtk4::Widget::is_mapped)
            .collect();
        let focused = GtkWindowExt::focus(&self.ui.window);
        let at = there.iter().position(|group| {
            focused
                .as_ref()
                .is_some_and(|focused| focused == group || focused.is_ancestor(group))
        });
        let Some(at) = at else {
            return;
        };
        if !matches!(to, To::TabForward | To::TabBackward) {
            // At the last one of a group the keyboard stays where it is.
            there[at].child_focus(to);
            return;
        }
        let next = if to == To::TabForward {
            there.get(at.saturating_add(1))
        } else {
            at.checked_sub(1).and_then(|before| there.get(before))
        };
        match next {
            Some(group) => {
                group.child_focus(To::TabForward);
            }
            None if to == To::TabForward => {
                self.ui.page_area.grab_focus();
            }
            None => self.focus_the_open_tab(),
        }
    }

    /// The open tab gets the keyboard, or the button that stands for all of them.
    fn focus_the_open_tab(&self) {
        let Some(built) = self.ui.tools.ribbon.built.borrow().clone() else {
            return;
        };
        let task = self.look_task();
        let open = built.each.iter().find(|(tab, _)| Some(*tab) == task);
        match open {
            Some((_, tab)) if tab.is_mapped() => tab.grab_focus(),
            _ => built.one_tab.grab_focus(),
        };
    }

    /// Shows in the ribbon what `look` says, where it differs from `before`.
    pub(super) fn show_the_ribbon(&self, before: Option<&Look>, look: &Look) {
        let widgets = &self.ui.tools.ribbon;
        let Some(built) = widgets.built.borrow().clone() else {
            return;
        };
        let before = before.filter(|before| before.form == Form::Large);
        if before.map(|before| before.task) != Some(look.task) {
            self.open_the_tab(&built, look.task);
        }
        if before.map(|before| before.body) != Some(look.body) {
            put_the_body(widgets, &built, look.body);
        }
        if before.map(|before| before.letters) != Some(look.letters)
            || before.map(|before| before.task) != Some(look.task)
        {
            show_the_letters(widgets, &built, look);
        }
    }

    /// The groups of `task` in place of those that stand, and its tab marked.
    fn open_the_tab(&self, built: &Built, task: Task) {
        let widgets = &self.ui.tools.ribbon;
        for (tab, button) in &built.each {
            let open = *tab == task;
            if open {
                button.set_state_flags(gtk4::StateFlags::CHECKED, false);
            } else {
                button.unset_state_flags(gtk4::StateFlags::CHECKED);
            }
            // The keyboard comes to the open one, and goes on from it with the arrows.
            button.set_focusable(open || button.has_focus());
            button.update_state(&[gtk4::accessible::State::Selected(Some(open))]);
        }
        built.one_tab.set_label(task.title());
        for old in widgets.groups.borrow_mut().drain(..) {
            built.strip.held.remove(&old.all);
        }
        let mut maker = Maker {
            me: &self.me,
            lamps: Vec::new(),
        };
        let groups: Vec<Shown> = ribbon::groups(task)
            .into_iter()
            .enumerate()
            .map(|(at, group)| shown(group, at, &mut maker))
            .collect();
        for group in &groups {
            group
                .all
                .insert_before(&built.strip.held, Some(&built.more));
        }
        built.more.set_visible(false);
        // As tall as the tallest of the first tab's groups, whatever tab is open, so that the page
        // stays where it is when another is opened.
        if built.strip.ground.content_height() == 0 {
            let first = ribbon::groups(Task::Read);
            let mut probe = Maker {
                me: &self.me,
                lamps: Vec::new(),
            };
            let height = first
                .into_iter()
                .enumerate()
                .map(|(at, group)| {
                    let probed = shown(group, at, &mut probe);
                    probed.take(Shape::Large);
                    built.strip.held.append(&probed.all);
                    let height = tall(probed.all.upcast_ref());
                    built.strip.held.remove(&probed.all);
                    height
                })
                .max();
            built
                .strip
                .ground
                .set_content_height(height.unwrap_or_default().saturating_add(6));
            let line = tall(built.line.held.upcast_ref());
            built.line.ground.set_content_height(line.saturating_add(4));
        }
        *widgets.groups.borrow_mut() = groups;
        *widgets.lamps.borrow_mut() = maker.lamps;
        widgets.fit();
    }

    /// The task whose tab or bar is shown.
    fn look_task(&self) -> Option<Task> {
        self.ui.tools.shown_task()
    }

    /// A key before anything else in the window has it. Answers whether the tools took it.
    pub(super) fn tool_key(
        &mut self,
        key: gdk::Key,
        keycode: u32,
        held: gdk::ModifierType,
    ) -> bool {
        let held = super::input::modifiers(held);
        if key == gdk::Key::F6 && !held.ctrl && !held.alt {
            self.go_round(held.shift);
            return true;
        }
        if self.state.tools.form != Form::Large {
            return false;
        }
        if key == gdk::Key::F1 && held.ctrl && !held.alt && !held.shift {
            return ribbon::fold_key(&mut self.state);
        }
        let press = match key {
            gdk::Key::Alt_L | gdk::Key::Alt_R => Press::Alt,
            gdk::Key::Escape => Press::Escape,
            _ if held.ctrl => Press::Other,
            _ => super::input::letter(key, keycode)
                .map_or(Press::Other, |letter| Press::Letter(letter, held.alt)),
        };
        self.press_the_ribbon(press)
    }

    /// `press` carried out, where it is the ribbon's.
    pub(super) fn press_the_ribbon(&mut self, press: Press) -> bool {
        match ribbon::press(&mut self.state, press) {
            Step::Pass => return false,
            Step::Taken => {}
            Step::File => {
                if let Some(built) = self.ui.tools.ribbon.built.borrow().as_ref() {
                    open_soon(&built.file);
                }
            }
            Step::Choose(Reach::Place(Place::Command(index))) => self.choose_command(index),
            Step::Choose(reach) => self.reach(reach),
        }
        true
    }

    /// What opens a menu is opened: the button itself, or the one its group is in this width.
    fn reach(&self, reach: Reach) {
        let widgets = &self.ui.tools.ribbon;
        let groups = widgets.groups.borrow();
        let at = match reach {
            Reach::Group(at) => Some(at),
            Reach::Place(place) => groups
                .iter()
                .position(|shown| shown.group.as_menu().contains(&place)),
        };
        let Some(shown) = at.and_then(|at| groups.get(at)) else {
            return;
        };
        let of_it = shown
            .menus
            .iter()
            .find(|(this, button)| *this == reach && button.is_mapped());
        match (of_it, shown.shape.get()) {
            (Some((_, button)), _) => open_soon(button),
            (None, Shape::More) => {
                if let Some(built) = widgets.built.borrow().as_ref() {
                    open_soon(&built.more);
                }
            }
            (None, _) if shown.one.is_mapped() => open_soon(&shown.one),
            // A group in sight with nothing behind its name: the keyboard goes there.
            (None, _) => {
                shown.all.child_focus(gtk4::DirectionType::TabForward);
            }
        }
    }

    /// F6: the keyboard goes from the tools to the bar of the task, to the side panel, to the page, to the
    /// line above it, to the strip beside it and round again, and backwards with Shift.
    fn go_round(&mut self, backwards: bool) {
        let tools = &self.ui.tools;
        let large = self.state.tools.form == Form::Large;
        let first: gtk4::Widget = if large {
            tools.ribbon.room.clone().upcast()
        } else {
            tools.start.clone().upcast()
        };
        let stops: Vec<gtk4::Widget> = [
            first.clone(),
            tools.bar.clone().upcast(),
            self.ui.tabs.clone().upcast(),
            self.ui.page_area.clone().upcast(),
        ]
        .into_iter()
        .chain(self.ui.message.line().map(|line| line.clone().upcast()))
        .chain([self.ui.strip.all.clone().upcast()])
        .filter(gtk4::Widget::is_mapped)
        .collect();
        let focused = GtkWindowExt::focus(&self.ui.window);
        let at = stops.iter().position(|stop| {
            focused
                .as_ref()
                .is_some_and(|focused| focused == stop || focused.is_ancestor(stop))
        });
        let count = stops.len();
        // A search that closed may leave the keyboard with nobody: a person is then at the page.
        let page = || {
            stops
                .iter()
                .position(|stop| *stop == self.ui.page_area)
                .unwrap_or(count.saturating_sub(1))
        };
        let start = at.unwrap_or_else(page);
        let after = stops.iter().skip(start.saturating_add(1));
        let onwards: Vec<&gtk4::Widget> = after.chain(stops.iter().take(start)).collect();
        let order: Vec<&gtk4::Widget> = if backwards {
            onwards.into_iter().rev().collect()
        } else {
            onwards
        };
        for stop in order {
            if *stop == first && large {
                self.focus_the_open_tab();
                return;
            }
            let taken = if *stop == self.ui.page_area {
                self.ui.page_area.grab_focus()
            } else {
                stop.child_focus(gtk4::DirectionType::TabForward)
            };
            if taken {
                return;
            }
        }
    }
}

/// What has room is looked at again whenever `ground` has another width: off the allocation this is
/// said in, since what does not fit is hidden, which asks for another.
fn fit_when_resized(ground: &gtk4::DrawingArea, me: &Weak<RefCell<Host>>) {
    let listener = me.clone();
    ground.connect_resize(move |_, _, _| {
        let listener = listener.clone();
        glib::idle_add_local_once(move || {
            with(&listener, |host| host.ui.tools.ribbon.fit());
        });
    });
}

/// Opens the menu of `button` once no call into the host is running: opening it asks the host which
/// of its switches are on.
fn open_soon(button: &gtk4::MenuButton) {
    let button = button.clone();
    glib::idle_add_local_once(move || button.popup());
}

/// The body between the tabs and the page, over the page, or nowhere.
fn put_the_body(widgets: &RibbonWidgets, built: &Built, body: Body) {
    let into = match body {
        Body::Open | Body::Folded => &widgets.room,
        Body::OverThePage => &widgets.over_the_page,
    };
    if built.body.parent().as_ref() != Some(into.upcast_ref()) {
        if let Some(old) = built.body.parent().and_downcast::<gtk4::Box>() {
            old.remove(&built.body);
        }
        into.append(&built.body);
    }
    built.body.set_visible(body != Body::Folded);
    widgets.over_the_page.set_visible(body == Body::OverThePage);
}

/// The letters `look` says are shown, each with the button it reaches.
fn show_the_letters(widgets: &RibbonWidgets, built: &Built, look: &Look) {
    let mut line = Vec::new();
    let mut body = Vec::new();
    match look.letters {
        Letters::Hidden => {}
        Letters::Tabs => {
            line.push((built.file.clone().upcast(), Task::File.letter()));
            for (task, tab) in &built.each {
                line.push((tab.clone().upcast(), task.letter()));
            }
            line.push((built.one_tab.clone().upcast(), look.task.letter()));
        }
        Letters::Commands => {
            let groups = widgets.groups.borrow();
            let lamps = widgets.lamps.borrow();
            for (reach, letter) in ribbon::letters(look.task) {
                if let Reach::Place(Place::Command(index)) = reach {
                    let of_it = lamps.iter().filter(|lamp| lamp.index == index);
                    body.extend(of_it.map(|lamp| (lamp.button.clone().upcast(), letter)));
                }
                for shown in groups.iter() {
                    let of_it = shown.menus.iter().filter(|(this, _)| *this == reach);
                    body.extend(of_it.map(|(_, button)| (button.clone().upcast(), letter)));
                }
                if let Reach::Group(at) = reach
                    && let Some(shown) = groups.get(at)
                {
                    body.push((shown.one.clone().upcast(), letter));
                }
            }
        }
    }
    built.line.show_letters(line);
    built.strip.show_letters(body);
}
