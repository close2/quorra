//! The tools in their large form: a line of tabs, one for each task, and beneath it the groups of
//! the open tab, large pictures over their words (ADRs 11127, 11188).
//!
//! It is the other form of what [`crate::tools`] says, over the same table of commands, and holds
//! no list of its own: a command stands in the tab, the group and the size its row in
//! [`ENTRIES`] states, so one that is added there arrives in both forms. A window asks:
//!
//! - [`line()`] and [`groups`] for what stands where, and [`file_menu`] for what *File* opens;
//! - [`fit_line`] and [`fit`] for what gives way in a narrow window, for the widths it measured;
//! - [`press`] for what a key means while the letters are shown, and [`letters`] for the letters.
//!
//! What the buttons show at a moment is [`crate::tools::look`]'s, in both forms.

use crate::keys::Position;
use crate::menu::{ENTRIES, Task, Weight};
use crate::native_window::WindowState;
use crate::tools::{Body, Form, Place, Tools, named, shown_task};

#[cfg(test)]
mod tests;

/// The groups of the tabs, in the order they stand in, tab after tab.
///
/// The table goes by the menus' headings, and *Read* takes its commands from three of them, so the
/// order here cannot be read off it. `tests::every_group_has_its_place` holds the two together.
const ORDER: [&str; 22] = [
    // Read
    "Page",
    "Size",
    "Layout",
    "Look",
    "Find",
    "Beside the page",
    // Comment
    "Words",
    "On the page",
    // Edit
    "Clipboard",
    "Things",
    "Take out",
    "Changes",
    // Pages
    "These pages",
    // Form
    "Fill",
    "Answers",
    "Build",
    // Sign
    "Believe",
    // Document
    "Files",
    "Scan",
    "Keep",
    "Inside",
    "Rules",
];

/// One group of a tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// What stands beneath it, and what a screen reader calls it.
    pub name: &'static str,
    /// Large pictures with their words beneath.
    pub large: Vec<Place>,
    /// Small pictures with their words beside, three to a column.
    pub small: Vec<Place>,
    /// What is seldom wanted: the menu the group's name opens.
    pub behind: Vec<Place>,
}

impl Group {
    /// All its things, in the order they stand in.
    fn all(&self) -> impl Iterator<Item = Place> {
        let all = self.large.iter().chain(&self.small).chain(&self.behind);
        all.copied()
    }

    /// The first thing of the group.
    #[must_use]
    pub fn first(&self) -> Option<Place> {
        self.all().next()
    }

    /// Whose picture stands for all of it where it is one button: the first of its things that has one.
    #[must_use]
    pub fn pictured(&self) -> Option<&'static str> {
        self.all().find_map(|place| {
            let label = match place {
                Place::Command(index) => ENTRIES[index].label,
                Place::Menu(menu) => menu.label,
                _ => return None,
            };
            crate::picture::picture(label).map(|_| label)
        })
    }

    /// Everything in it, with a line between what is in sight and what is behind its name: a menu
    /// that stands for the whole group.
    #[must_use]
    pub fn as_menu(&self) -> Vec<Place> {
        let mut all: Vec<Place> = self.large.iter().chain(&self.small).copied().collect();
        if !all.is_empty() && !self.behind.is_empty() {
            all.push(Place::Line);
        }
        all.extend(&self.behind);
        all
    }
}

/// The tasks that have a tab: those with a command in it, in their order.
pub fn tabs() -> impl Iterator<Item = Task> {
    Task::ALL.into_iter().filter(|task| {
        ENTRIES
            .iter()
            .any(|entry| entry.task == *task && entry.weight != Weight::Always)
    })
}

/// What *File* tells a person who rests on it.
pub const FILE_TIP: &str = "Opens, saves, prints and closes documents.";

/// What a tab tells a person who rests on it.
#[must_use]
pub const fn tab_tip(task: Task) -> &'static str {
    match task {
        Task::File => FILE_TIP,
        Task::Read => "Shows the tools for finding one's way and for looking at the page.",
        Task::Comment => "Shows the tools for writing on the page.",
        Task::Edit => "Shows the tools for changing what stands on the page.",
        Task::Pages => "Shows the tools for the pages: their order, and which there are.",
        Task::Form => "Shows the tools for filling in a form, and for making one.",
        Task::Sign => "Shows the tools for signing, and for learning who signed.",
        Task::Document => "Shows the tools for the document as a whole.",
    }
}

/// The groups of the tab of `task`, from the start of the line to its end.
///
/// Within a group what the plain row shows too comes first and in the row's order, since a person
/// who knows one form looks for it so in the other, and the rest in the menus' order.
#[must_use]
pub fn groups(task: Task) -> Vec<Group> {
    let mut entries: Vec<_> = ENTRIES
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.task == task)
        .collect();
    entries.sort_by_key(|(_, entry)| entry.row.unwrap_or(u8::MAX));
    let mut groups: Vec<Group> = Vec::new();
    for (index, entry) in entries {
        let at = groups.iter().position(|group| group.name == entry.group);
        let at = at.unwrap_or_else(|| {
            let last = groups.len();
            groups.push(Group {
                name: entry.group,
                large: Vec::new(),
                small: Vec::new(),
                behind: Vec::new(),
            });
            last
        });
        let group = &mut groups[at];
        let into = match entry.weight {
            Weight::Large => &mut group.large,
            Weight::Small => &mut group.small,
            Weight::Behind => &mut group.behind,
            // Beside the tabs, or in the *File* menu.
            Weight::Always | Weight::Menu => continue,
        };
        let place = entry.within.map_or(Place::Command(index), Place::Menu);
        if !into.contains(&place) {
            into.push(place);
        }
    }
    groups.retain(|group| group.first().is_some());
    groups.sort_by_key(|group| ORDER.iter().position(|name| *name == group.name));
    groups
}

/// The line of tabs: *File* and what is always at hand, the tabs, and at its end where one is and
/// how large it is shown, which stay in sight when the body is folded.
#[must_use]
pub fn line() -> Vec<Place> {
    let command = |label| named(label).map(Place::Command);
    [
        Some(Place::File),
        command("Save"),
        command("Undo"),
        command("Redo"),
        Some(Place::Tabs),
        Some(Place::Hand),
        Some(Place::Space),
        Some(Place::Page),
        Some(Place::Size),
        Some(Place::Search),
        command("Small in One Row"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What *File* opens, with a line between its parts, and after them those of the commands beside
/// the tabs that a narrow window has no room for: `lost`.
#[must_use]
pub fn file_menu(lost: &[Place]) -> Vec<Place> {
    let mut menu = Vec::new();
    for (index, entry) in ENTRIES.iter().enumerate() {
        let place = entry.within.map_or(Place::Command(index), Place::Menu);
        if entry.task == Task::File && !menu.contains(&place) {
            if entry.line && !menu.is_empty() {
                menu.push(Place::Line);
            }
            menu.push(place);
        }
    }
    let lost: Vec<Place> = lost
        .iter()
        .copied()
        .filter(|place| matches!(place, Place::Command(_)) && !menu.contains(place))
        .collect();
    if !lost.is_empty() {
        menu.push(Place::Line);
        menu.extend(lost);
    }
    menu
}

/// How a group is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// With its large pictures.
    Large,
    /// With small pictures only, three to a column.
    Small,
    /// As one button that opens it.
    One,
    /// Behind *more*, at the end of the body.
    More,
}

/// How wide a group is in each shape it can be drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Widths {
    /// As [`Shape::Large`].
    pub large: i32,
    /// As [`Shape::Small`].
    pub small: i32,
    /// As [`Shape::One`].
    pub one: i32,
}

/// The shape of each group in a body `room` wide, where the button *more* takes `more`.
///
/// The groups at the end give way first: they lose their large pictures, then become one button
/// each, and last go behind *more* (ADR 11127 point 7).
#[must_use]
pub fn fit(groups: &[Widths], room: i32, more: i32) -> Vec<Shape> {
    let wide = |at: usize, shape: Shape| match shape {
        Shape::Large => groups[at].large,
        Shape::Small => groups[at].small,
        Shape::One => groups[at].one,
        Shape::More => 0,
    };
    let taken = |shapes: &[Shape]| -> i32 {
        let button = if shapes.contains(&Shape::More) {
            more
        } else {
            0
        };
        let each = shapes
            .iter()
            .enumerate()
            .map(|(at, shape)| wide(at, *shape));
        each.fold(button, i32::saturating_add)
    };
    let mut shapes = vec![Shape::Large; groups.len()];
    for next in [Shape::Small, Shape::One, Shape::More] {
        for at in (0..groups.len()).rev() {
            if taken(&shapes) <= room {
                return shapes;
            }
            // One small command is no wider than the button that would stand for it.
            if wide(at, next) < wide(at, shapes[at]) {
                shapes[at] = next;
            }
        }
    }
    shapes
}

/// Under this width the tabs are one button that names the open one, in logical pixels.
pub const NARROW: i32 = 700;

/// What stands in the line of tabs in a window of some width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Whether the tabs are one button with the name of the open one.
    pub one_tab: bool,
    /// Which of the places are there.
    pub stays: Vec<bool>,
}

/// What stays of [`line()`] in `room`, where the place at an index is `widths[index]` wide and the
/// tabs as one button are `one_tab` wide. The room between is given as 0.
///
/// The field for a command goes first, then the tabs become one button, then the commands go, and
/// the size after them. *File*, the tabs, the tool in the hand and the page's number stay.
#[must_use]
pub fn fit_line(widths: &[i32], one_tab: i32, room: i32) -> Line {
    let places = line();
    let mut fitted = Line {
        one_tab: room < NARROW,
        stays: vec![true; places.len()],
    };
    let taken = |line: &Line| -> i32 {
        places
            .iter()
            .zip(widths)
            .zip(&line.stays)
            .filter(|(_, stays)| **stays)
            .map(|((place, wide), _)| {
                if *place == Place::Tabs && line.one_tab {
                    one_tab
                } else {
                    *wide
                }
            })
            .fold(0, i32::saturating_add)
    };
    let last = |place: Place| match place {
        Place::Search => Some(0),
        Place::Command(_) => Some(1),
        Place::Size => Some(2),
        _ => None,
    };
    let mut order: Vec<usize> = (0..places.len())
        .rev()
        .filter(|at| last(places[*at]).is_some())
        .collect();
    order.sort_by_key(|at| last(places[*at]));
    for at in order {
        if taken(&fitted) > room && places[at] != Place::Search {
            fitted.one_tab = true;
        }
        if taken(&fitted) <= room {
            break;
        }
        fitted.stays[at] = false;
    }
    fitted
}

/// The tools take `form`, and are shown if they were hidden: who chooses a form wants to see it.
/// The page, the task and the tool in the hand stay.
pub(crate) fn change_form(tools: &mut Tools, form: Form) {
    tools.form = form;
    tools.hidden = false;
    tools.body = tools.body.put_away();
    tools.letters = Letters::Hidden;
}

/// The body is folded away, or stands under the tabs again.
pub(crate) fn fold(tools: &mut Tools) {
    tools.body = match tools.body {
        Body::Open => Body::Folded,
        Body::Folded | Body::OverThePage => Body::Open,
    };
}

/// Ctrl+F1 was pressed. Answers whether the ribbon took it.
pub fn fold_key(window: &mut WindowState) -> bool {
    let there = in_sight(window);
    if there {
        fold(&mut window.tools);
    }
    there
}

/// The body that was opened over the page is put away: something else was pressed.
pub fn put_away(window: &mut WindowState) {
    window.tools.put_away();
}

/// A person pressed the tab of `task` in `window` ([`Tools::press_tab`]).
pub fn tab_pressed(window: &mut WindowState, task: Task) -> Option<&'static str> {
    window.tools.press_tab(task)
}

/// Another tab was chosen with the arrows in `window` ([`Tools::reach_tab`]).
pub fn tab_reached(window: &mut WindowState, task: Task) {
    window.tools.reach_tab(task);
}

/// What the ribbon does by itself, whether or not the window has a document.
impl Tools {
    /// The body that was opened over the page is put away: something else was pressed.
    pub fn put_away(&mut self) {
        self.body = self.body.put_away();
        self.letters = Letters::Hidden;
    }

    /// The body is folded away, or stands under the tabs again.
    pub fn fold(&mut self) {
        fold(self);
    }

    /// A person pressed the tab of `task`: it opens, or, being the open one, folds the body away.
    /// With the body folded, a tab opens it over the page and the same tab closes it. Answers what
    /// the window says, for the one press that takes something away.
    pub fn press_tab(&mut self, task: Task) -> Option<&'static str> {
        let open = shown_task(*self) == task;
        self.letters = Letters::Hidden;
        self.task = task;
        match self.body {
            Body::Open if open => {
                self.body = Body::Folded;
                Some("The tools are folded away. Ctrl+F1 brings them back.")
            }
            Body::Open => None,
            Body::OverThePage if open => {
                self.body = Body::Folded;
                None
            }
            Body::Folded | Body::OverThePage => {
                self.body = Body::OverThePage;
                None
            }
        }
    }

    /// Another tab was chosen with the arrows, or by its letter, which only go to it and never fold.
    pub fn reach_tab(&mut self, task: Task) {
        self.letters = Letters::Hidden;
        self.task = task;
        if self.body == Body::Folded {
            self.body = Body::OverThePage;
        }
    }

    /// The task whose tab is open: *Read* where the form has none for the one chosen.
    #[must_use]
    pub fn open_tab(&self) -> Task {
        shown_task(*self)
    }
}

/// Whether the ribbon is on the screen.
fn in_sight(window: &WindowState) -> bool {
    window.tools.form == Form::Large
        && !window.tools.hidden
        && window.presenting.chrome().tool_bar
        && !window.presenting.full_screen()
}

/// Which letters are shown on the ribbon, for a person who works it by the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Letters {
    /// None.
    #[default]
    Hidden,
    /// Those of *File* and the tabs.
    Tabs,
    /// Those of what stands in the open tab ([`letters`]).
    Commands,
}

/// What a letter or a digit of the open tab reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// A command, or a button that opens a menu.
    Place(Place),
    /// The group at this index: the button it is in a narrow window, else the menu behind its name.
    Group(usize),
}

/// The letter of each thing in the tab of `task`.
///
/// A group has its place as a digit. A command has the first letter of one of its words that is
/// still free, or else any letter of its name; J, Y and Z are left out, since they are elsewhere on
/// other countries' keyboards (ADR 11127 point 8). The width of the window changes none of them.
#[must_use]
pub fn letters(task: Task) -> Vec<(Reach, char)> {
    let mut given: Vec<(Reach, char)> = Vec::new();
    for (at, (group, digit)) in groups(task).iter().zip('1'..='9').enumerate() {
        given.push((Reach::Group(at), digit));
        for place in group.large.iter().chain(&group.small) {
            let label = match place {
                Place::Command(index) => ENTRIES[*index].label,
                Place::Menu(menu) => menu.label,
                _ => continue,
            };
            let initials = label.split(' ').filter_map(|word| word.chars().next());
            let letter = initials
                .chain(label.chars())
                .chain('A'..='X')
                .map(|letter| letter.to_ascii_uppercase())
                .find(|letter| {
                    matches!(letter, 'A'..='I' | 'K'..='X')
                        && given.iter().all(|(_, taken)| taken != letter)
                });
            if let Some(letter) = letter {
                given.push((Reach::Place(*place), letter));
            }
        }
    }
    given
}

/// A key as the ribbon tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// Alt went down.
    Alt,
    /// Alt went up.
    AltReleased,
    /// Escape.
    Escape,
    /// A letter or a digit, and whether Alt was held with it and nothing else was.
    Letter(char, bool),
    /// Any other key, or a button of the mouse.
    Other,
}

/// What a press means to the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Nothing: the window goes on with it.
    Pass,
    /// It is taken, and what is shown says the rest.
    Taken,
    /// The *File* menu opens.
    File,
    /// This is chosen.
    Choose(Reach),
}

/// What `press` means while the ribbon is in sight.
///
/// Alt alone, pressed and let go, shows the letters of the tabs and takes them away again; a letter
/// then, or with Alt held, opens its tab and shows the letters in it; one of those chooses. Escape
/// goes back one step, and any other key puts the letters away and is the window's own.
pub fn press(window: &mut WindowState, press: Press) -> Step {
    let alone = std::mem::replace(&mut window.tools.alt_alone, press == Press::Alt);
    if !in_sight(window) {
        window.tools.letters = Letters::Hidden;
        return Step::Pass;
    }
    let shown = window.tools.letters;
    match press {
        Press::Alt => Step::Pass,
        Press::AltReleased => {
            if !alone {
                return Step::Pass;
            }
            window.tools.letters = match shown {
                Letters::Hidden => Letters::Tabs,
                Letters::Tabs | Letters::Commands => Letters::Hidden,
            };
            Step::Taken
        }
        Press::Escape => {
            window.tools.letters = match shown {
                Letters::Hidden => return Step::Pass,
                Letters::Tabs => Letters::Hidden,
                Letters::Commands => {
                    window.tools.body = window.tools.body.put_away();
                    Letters::Tabs
                }
            };
            Step::Taken
        }
        Press::Letter(letter, alt) => {
            let letter = letter.to_ascii_uppercase();
            if alt || shown == Letters::Tabs {
                return match task_of(letter) {
                    Some(Task::File) => {
                        window.tools.letters = Letters::Hidden;
                        Step::File
                    }
                    Some(task) => {
                        tab_reached(window, task);
                        window.tools.letters = Letters::Commands;
                        Step::Taken
                    }
                    None if alt => {
                        window.tools.letters = Letters::Hidden;
                        Step::Pass
                    }
                    None => Step::Taken,
                };
            }
            if shown == Letters::Hidden {
                return Step::Pass;
            }
            let all = letters(shown_task(window.tools));
            match all.into_iter().find(|(_, given)| *given == letter) {
                Some((reach, _)) => {
                    window.tools.letters = Letters::Hidden;
                    Step::Choose(reach)
                }
                None => Step::Taken,
            }
        }
        Press::Other => {
            window.tools.letters = Letters::Hidden;
            Step::Pass
        }
    }
}

/// The tab, or *File*, a letter opens: those of the menus that have no tab lead to the one that has
/// their commands, so that a letter learnt in the menu bar is never lost.
fn task_of(letter: char) -> Option<Task> {
    std::iter::once(Task::File)
        .chain(tabs())
        .find(|task| task.letter() == letter || other_letters(*task).contains(letter))
}

/// The letters that open the tab of `task`, or *File*, beside the one that is shown: those of the
/// menus whose commands stand there and that have no tab.
#[must_use]
pub const fn other_letters(task: Task) -> &'static str {
    match task {
        Task::Read => "VG",
        Task::File => "H",
        _ => "",
    }
}

/// The letter or the digit a United States board has at `position`, for a keyboard that writes
/// another script: [`crate::keys::latin_letter`] over the whole alphabet, since a letter here
/// stands for a command's name and not for a row of the key table (ADR 4139).
#[must_use]
pub fn letter_at(position: Position) -> Option<char> {
    match position {
        // The four rows begin at `KEY_1`, `KEY_Q`, `KEY_A` and `KEY_Z`, plus XKB's eight.
        Position::Xkb(code) => [
            (10, "123456789"),
            (24, "QWERTYUIOP"),
            (38, "ASDFGHJKL"),
            (52, "ZXCVBNM"),
        ]
        .into_iter()
        .find_map(|(first, keys)| {
            let at = usize::try_from(code.checked_sub(first)?).ok()?;
            keys.chars().nth(at)
        }),
        // The virtual keys of letters and digits are their characters in ASCII (`winuser.h`).
        Position::WindowsVirtualKey(code) => char::from_u32(code)
            .filter(|letter| letter.is_ascii_uppercase() || matches!(letter, '1'..='9')),
    }
}

/// `label` on the one or two lines it has beneath a large picture, broken where the longer of the
/// two is shortest. What is as short as *Highlight* stays on one.
#[must_use]
pub fn in_two_lines(label: &str) -> String {
    let long = |words: &str| words.chars().count();
    let best = label
        .match_indices(' ')
        .filter_map(|(at, _)| {
            label[at..]
                .strip_prefix(' ')
                .map(|rest| (&label[..at], rest))
        })
        .min_by_key(|(first, second)| long(first).max(long(second)));
    match best {
        Some((first, second)) if long(label) > 9 => format!("{first}\n{second}"),
        _ => label.to_owned(),
    }
}
