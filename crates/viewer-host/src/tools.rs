//! The tools beside the page: which form they have, which task is chosen, which tool is in the
//! hand, and what stands in the row and in the bar beneath it now (ADRs 10752, 10757, 11127,
//! 11164). What stands in the other form is [`crate::ribbon`]'s.
//!
//! A window asks three things of this module and decides none of them itself:
//!
//! - [`layout`] says what stands where on a system, and [`bar`] what a task's bar holds, both as
//!   [`Place`]s over the one table of commands ([`crate::menu::ENTRIES`]). Neither changes while
//!   the window is up, so a window builds its buttons from them once.
//! - [`look`] says what those buttons and the two fields show at this moment. It is one value that
//!   compares, so a window that keeps the last one touches a widget only when something changed.
//! - [`page_typed`] and [`size_typed`] say what a person typed into a field means, or why it means
//!   nothing.
//!
//! **What is not here**: a width in pixels, which is a toolkit's to measure. [`fit`] takes the
//! widths a window measured and says which places go behind *more*.

#[cfg(test)]
pub(crate) mod tests;

use viewer_core::{Answer, Command, PageTarget, Query, Zoom};

use crate::answering::Answering;
use crate::keys::{ACTUAL_SIZE, System, WindowAct};
use crate::menu::{Does, ENTRIES, Entry, Submenu, Task, Weight};
use crate::native_window::WindowState;
use crate::ribbon::{self, Letters};

/// Which of the two forms the tools have (ADR 11127). Both hold the same commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Form {
    /// Small pictures in one row, and the bar of the task beneath it.
    #[default]
    Small,
    /// Large pictures with their words, one tab for each task: the ribbon, which has no bar since
    /// the open tab is one.
    Large,
}

impl Form {
    /// The form a person meets first in the window made for `system` itself (ADR 11127 point 6):
    /// on Windows the ribbon, which most programs there have, and elsewhere the row.
    #[must_use]
    pub const fn first(system: System) -> Self {
        match system {
            System::Windows => Self::Large,
            System::Gnome | System::Kde | System::Plain => Self::Small,
        }
    }
}

/// What a window remembers of its tools: the choices a person made, never what follows from them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tools {
    /// The form the person chose.
    pub form: Form,
    /// The task whose bar stands beneath the row, or whose tab is open.
    pub task: Task,
    /// Whether the person hid the tools, whichever form they have.
    pub hidden: bool,
    /// Where the groups of the open tab are, in the form that has tabs.
    pub body: Body,
    /// Which letters the ribbon shows.
    pub(crate) letters: Letters,
    /// Whether Alt went down and nothing was pressed since.
    pub(crate) alt_alone: bool,
    /// The tool that was in the hand when [`look`] last looked, so that one taken up since is known
    /// from one held all along.
    hand: Option<Tool>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            form: Form::Small,
            task: Task::Read,
            hidden: false,
            body: Body::Open,
            letters: Letters::Hidden,
            alt_alone: false,
            hand: None,
        }
    }
}

/// What [`crate::picture::picture`] calls the button that opens the rest of a row.
pub const MORE: &str = "more";

/// The tasks a person can choose now, in either form: those that have a tab in the ribbon, so that a
/// task is found in both forms or in neither (ADRs 11127, 11296).
///
/// *Pages* comes with its first command; an empty bar would teach a person that bars may be empty.
pub const TASKS: [Task; 6] = [
    Task::Read,
    Task::Comment,
    Task::Edit,
    Task::Form,
    Task::Sign,
    Task::Document,
];

/// A tool that stays in the hand: while it does, a press on the page is the tool's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// The next drag draws a box to write in.
    TextBox,
    /// The next press is where a note goes.
    Note,
    /// The next press puts the chosen file's pin on the page.
    AttachedFile,
    /// A drag marks words, or a place, to be blacked out.
    BlackOut,
    /// A press takes hold of what is there.
    HeldThing,
    /// A press is a point of what is measured.
    Measure,
}

impl Tool {
    /// The entry of the table that takes the tool up.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TextBox => "Text Box",
            Self::Note => "Note",
            Self::AttachedFile => "Attach a File to a Page…",
            Self::BlackOut => "Black Out…",
            Self::HeldThing => "Move or Resize",
            Self::Measure => "Measure",
        }
    }
}

/// Whether choosing the entry takes up a tool, which a double click on its button keeps in the hand
/// ([`keep_in_the_hand`]).
#[must_use]
pub fn is_a_tool(entry: &Entry) -> bool {
    [
        Tool::TextBox,
        Tool::Note,
        Tool::AttachedFile,
        Tool::BlackOut,
        Tool::HeldThing,
        Tool::Measure,
    ]
    .iter()
    .any(|tool| tool.label() == entry.label)
}

/// Whether a button for the entry can stand as on ([`Lit::on`]): what it does is a switch, a tool or
/// the side panel. A window makes such a button of the kind that says so to a screen reader.
///
/// The two forms of the tools are switches in a menu, where both stand and one is ticked. The button
/// of either stands only while the other form does, so it is never on and is a plain button.
#[must_use]
pub fn can_stand_as_on(entry: &Entry, system: System) -> bool {
    (entry.is_switch(system) && !matches!(entry.does, Does::Tools(_)))
        || is_a_tool(entry)
        || entry.acts(system) == Some(WindowAct::Panel)
}

/// One thing in the row, in the foot or in a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A button for the entry of [`ENTRIES`] at this index.
    Command(usize),
    /// A button that opens this menu.
    Menu(&'static Submenu),
    /// The field with the page's number.
    Page,
    /// The field with the size.
    Size,
    /// The choice of the task.
    Task,
    /// The tool in the hand, where no button in sight is its own ([`Look::apart`]).
    Hand,
    /// A line between groups.
    Line,
    /// Room that pushes what follows to the far end.
    Space,
    /// The button that opens the *File* menu, which stands in the ribbon alone, as the tabs do.
    File,
    /// The tabs, one for each task.
    Tabs,
    /// The field in which a command is looked for.
    Search,
}

/// What stands where in the small form on one system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The row above the page. On GNOME it is the header bar, whose title stands at the
    /// [`Place::Space`].
    pub row: Vec<Place>,
    /// The row at the foot of the page, which only GNOME has: its header bar holds few things.
    pub foot: Vec<Place>,
    /// What stands beside the foot's first things while words are marked, and not otherwise: what one
    /// marks words for, one step away (ADR 11167).
    pub for_marked_words: Vec<Place>,
}

/// A place as the lists below write it, a command by its name in the table.
enum Slot {
    Named(&'static str),
    Is(Place),
}

use Slot::{Is, Named};

/// The button at the end of the row, which changes to the form with words. It stands in the row and
/// in no column of the table, since the row has it for what it is and not for what it does.
const LARGE: &str = "Large with Words";

/// The button that opens the list of every command, one step away, since who does not know a command's
/// name does not know its menu either (ADR 11312).
const COMMANDS: &str = "Find a Command…";

/// The row where one row holds everything (ADR 10757 point 1).
const ONE_ROW: &[Slot] = &[
    Named("Side Panel"),
    Is(Place::Line),
    Named("Back"),
    Named("Forward"),
    Is(Place::Line),
    Is(Place::Page),
    Named("Previous Page"),
    Named("Next Page"),
    Is(Place::Line),
    Named("Zoom Out"),
    Is(Place::Size),
    Named("Zoom In"),
    Is(Place::Line),
    Named("Undo"),
    Named("Redo"),
    Is(Place::Line),
    Named("Highlight"),
    Named("Text Box"),
    Is(Place::Hand),
    Is(Place::Space),
    Named("Find…"),
    Named(COMMANDS),
    Is(Place::Task),
    Is(Place::Line),
    Named("Save"),
    Named("Print…"),
    Named(LARGE),
];

/// GNOME's header bar, whose guide wants few controls in it.
const HEADER: &[Slot] = &[
    Named("Side Panel"),
    Named("Open…"),
    Is(Place::Hand),
    Is(Place::Space),
    Named("Find…"),
    Is(Place::Task),
    Named(LARGE),
];

/// GNOME's small row at the foot of the page: what the header bar has no room for, which its guide
/// wants short.
const FOOT: &[Slot] = &[
    Is(Place::Page),
    Named("Previous Page"),
    Named("Next Page"),
    Is(Place::Line),
    Named("Undo"),
    Named("Redo"),
    Is(Place::Line),
    Named("Text Box"),
    Is(Place::Space),
    Named(COMMANDS),
    Named("Zoom Out"),
    Is(Place::Size),
    Named("Zoom In"),
];

/// Where the entry called `label` is in the table.
pub(crate) fn named(label: &str) -> Option<usize> {
    ENTRIES.iter().position(|entry| entry.label == label)
}

/// The places `slots` name. `tests::every_name_in_a_row_is_in_the_table` holds that none is lost.
fn places(slots: &[Slot]) -> Vec<Place> {
    slots
        .iter()
        .filter_map(|slot| match slot {
            Named(label) => named(label).map(Place::Command),
            Is(place) => Some(*place),
        })
        .collect()
}

/// What stands in the row, and at the foot, on `system`.
#[must_use]
pub fn layout(system: System) -> Layout {
    match system {
        System::Gnome => Layout {
            row: places(HEADER),
            foot: places(FOOT),
            for_marked_words: places(&[Named("Highlight")]),
        },
        System::Windows | System::Kde => Layout {
            row: places(ONE_ROW),
            foot: Vec::new(),
            for_marked_words: Vec::new(),
        },
        // The window that draws itself has the row alone, so nothing there changes to the other form
        // (ADR 11127 point 6).
        System::Plain => {
            let mut row = places(ONE_ROW);
            // Its *more* is the list of commands (ADR 11297).
            let not_here = [LARGE, COMMANDS].map(|label| named(label).map(Place::Command));
            row.retain(|place| !not_here.contains(&Some(*place)));
            Layout {
                row,
                foot: Vec::new(),
                for_marked_words: Vec::new(),
            }
        }
    }
}

/// The bar of a task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bar {
    /// The large commands of the task and then the small ones, with a line between groups.
    pub shown: Vec<Place>,
    /// What the ribbon has behind a group's arrow, which stands under the bar's *more*.
    pub behind: Vec<Place>,
}

/// What the bar of `task` holds on `system`: nothing for [`Task::Read`], whose commands are the
/// row's, and otherwise the task's commands but for those the row shows already.
#[must_use]
pub fn bar(system: System, task: Task) -> Bar {
    let mut bar = Bar::default();
    if task == Task::Read {
        return bar;
    }
    let above = layout(system);
    let above: Vec<Place> = above.row.into_iter().chain(above.foot).collect();
    for weight in [Weight::Large, Weight::Small, Weight::Behind] {
        let into = if weight == Weight::Behind {
            &mut bar.behind
        } else {
            &mut bar.shown
        };
        let mut group = None;
        for (index, entry) in ENTRIES.iter().enumerate() {
            if entry.task != task || entry.weight != weight {
                continue;
            }
            let place = entry.within.map_or(Place::Command(index), Place::Menu);
            if above.contains(&place) || into.contains(&place) {
                continue;
            }
            if group != Some(entry.group) && !into.is_empty() {
                into.push(Place::Line);
            }
            group = Some(entry.group);
            into.push(place);
        }
    }
    bar
}

/// Whether the entry's picture is understood without its words, so that a button in a row or a bar
/// has none: the few pictures most people know (ADR 11128 point 6).
#[must_use]
pub fn stands_without_words(entry: &Entry) -> bool {
    matches!(
        entry.label,
        "Side Panel"
            | "Back"
            | "Forward"
            | "Previous Page"
            | "Next Page"
            | "Zoom Out"
            | "Zoom In"
            | "Find…"
            | "Save"
            | "Print…"
            | "Undo"
            | "Redo"
            | "Highlight"
            | "Text Box"
            | "Large with Words"
            | "Small in One Row"
    )
}

/// Which of `places` stay in sight in a row `room` wide, where the place at an index is
/// `widths[index]` wide and the button *more* takes `more`.
///
/// The field and the button for a command go first, since the list opens without them too, then the last thing
/// before the others; the size and then the page's number go last of all, since they say where one is
/// (ADRs 10757 point 6, 11204).
/// Lines and the room between are given up for free, a line that would stand at an end or beside
/// another among them, so a caller gives a [`Place::Space`] the width 0.
#[must_use]
pub fn fit(places: &[Place], widths: &[i32], room: i32, more: i32) -> Vec<bool> {
    let left = |shown: &[bool]| {
        let mut left = shown.to_vec();
        tidy(places, &mut left);
        left
    };
    let taken = |shown: &[bool]| -> i32 {
        let left = left(shown);
        let widths = left.iter().zip(widths).filter(|(stays, _)| **stays);
        widths.map(|(_, width)| *width).sum()
    };
    let commands = named(COMMANDS).map(Place::Command);
    let mut shown = vec![true; places.len()];
    if taken(&shown) > room {
        let last = |place: Place| match place {
            Place::Page => 3,
            Place::Size => 2,
            Place::Search => 0,
            place if Some(place) == commands => 0,
            _ => 1,
        };
        let mut order: Vec<usize> = (0..places.len())
            .rev()
            .filter(|at| !matches!(places[*at], Place::Line | Place::Space))
            .collect();
        order.sort_by_key(|at| last(places[*at]));
        for at in order {
            if taken(&shown).saturating_add(more) <= room {
                break;
            }
            shown[at] = false;
        }
    }
    left(&shown)
}

/// Takes away each line with nothing on one side of it, or another line before it.
fn tidy(places: &[Place], stays: &mut [bool]) {
    let mut pending: Option<usize> = None;
    let mut begun = false;
    for at in 0..places.len() {
        if !stays[at] {
            continue;
        }
        match places[at] {
            Place::Line => {
                stays[at] = false;
                if begun {
                    pending = pending.or(Some(at));
                }
            }
            Place::Space => {
                pending = None;
                begun = false;
            }
            _ => {
                if let Some(line) = pending.take() {
                    stays[line] = true;
                }
                begun = true;
            }
        }
    }
}

/// What the field with the page's number shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageField {
    /// What stands in the field: the name the document gives the page, else its place; empty
    /// where no document is shown.
    pub shown: String,
    /// What stands beside it: *of 212*, or *(4 of 212)* where the field has a name.
    pub beside: String,
}

/// What the field with the size shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SizeField {
    /// The size in hundredths of the page's actual size, and which way of fitting is on; empty
    /// where no page is shown.
    pub shown: String,
    /// Which of [`SIZES`] is on.
    pub chosen: Option<usize>,
}

/// What a button shows beyond its picture and its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lit {
    /// The entry's index in [`ENTRIES`].
    pub entry: usize,
    /// Why the command can do nothing now, or nothing where it can.
    pub dimmed: Option<&'static str>,
    /// Whether what it switches is on, or its tool is in the hand.
    pub on: bool,
}

/// What the pointer over the page says of the tool in the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Aim {
    /// No tool is in the hand: the pointer says what is under it.
    #[default]
    Nothing,
    /// A press begins something at that very point: a cross.
    Point,
    /// A press takes hold of what is there: an open hand.
    Thing,
}

/// Where the groups of the open tab are, in the form that has tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Between the tabs and the page.
    Open,
    /// Folded away: only the tabs are there.
    Folded,
    /// Folded, and over the page until something is chosen.
    OverThePage,
}

impl Body {
    /// Where it is once what stands over the page has been put away.
    pub(crate) fn put_away(self) -> Self {
        match self {
            Self::OverThePage => Self::Folded,
            Self::Open | Self::Folded => self,
        }
    }
}

/// Everything the tools show at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// Which form they have.
    pub form: Form,
    /// The task chosen, whose [`bar`] stands beneath the row or whose tab is open.
    pub task: Task,
    /// Where the open tab's groups are.
    pub body: Body,
    /// Which letters the ribbon shows.
    pub letters: Letters,
    /// Every command that has a button in sight.
    pub lit: Vec<Lit>,
    /// The entry of the tool in the hand where no button in sight is its own: it gets one, at
    /// [`Place::Hand`], because one has to see what is in the hand and how to put it down.
    pub apart: Option<usize>,
    /// What the pointer over the page shows.
    pub aim: Aim,
    /// Whether the person hid the tools.
    pub hidden: bool,
    /// The page's field.
    pub page: PageField,
    /// The size's field.
    pub size: SizeField,
    /// What *Undo* and *Redo* say they would do ([`Entry::tip_with`]).
    pub steps: crate::past::Steps,
}

/// What the tools show now. `display` is the display's device pixels for each logical one, and
/// `panel` whether the side panel is shown, which is the window's to know.
///
/// **A tool taken up since the last look brings its bar with it and is the only one in the hand**
/// (ADR 10752 points 3 and 5). It is done here, where every way ends — the menu, a letter, a
/// button — rather than at each of them.
pub fn look(window: &mut WindowState, system: System, display: f32, panel: bool) -> Look {
    let hand = one_in_the_hand(window);
    let lamp = |entry: &Entry| Lamp {
        dimmed: entry.dimmed(window),
        on: entry.checked(system, window) == Some(true),
    };
    let steps = crate::past::Steps::of(&window.viewer, window.documents.focused());
    let around = Around {
        viewer: &window.viewer,
        steps,
        display,
        panel,
    };
    look_of(&window.tools, hand, system, &around, &lamp)
}

/// Whether a command can do anything now, and whether what it switches is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lamp {
    /// Why it can do nothing now.
    pub dimmed: Option<&'static str>,
    /// Whether what it switches is on.
    pub on: bool,
}

/// What [`look_of`] reads of a window beside its tools.
pub struct Around<'a> {
    /// The viewer of the document in front.
    pub viewer: &'a dyn Answering,
    /// What *Undo* and *Redo* would do there.
    pub steps: crate::past::Steps,
    /// The display's device pixels for each logical one.
    pub display: f32,
    /// Whether the side panel is shown.
    pub panel: bool,
}

impl std::fmt::Debug for Around<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Around")
            .field("steps", &self.steps)
            .field("display", &self.display)
            .field("panel", &self.panel)
            .finish_non_exhaustive()
    }
}

/// [`look`] for a window that keeps no [`WindowState`]: `hand` is what [`Tools::take`] answered, and
/// `lamp` how a command stands in that window.
#[must_use]
pub fn look_of(
    tools: &Tools,
    hand: Option<Tool>,
    system: System,
    around: &Around<'_>,
    lamp: &dyn Fn(&Entry) -> Lamp,
) -> Look {
    let task = shown_task(*tools);
    let body = tools.body;
    let mut lit: Vec<Lit> = Vec::new();
    for place in in_sight(system, tools.form, task, body) {
        if let Place::Command(index) = place {
            let entry = &ENTRIES[index];
            let lamp = lamp(entry);
            let on = hand.is_some_and(|tool| tool.label() == entry.label)
                || lamp.on
                || (around.panel && entry.acts(system) == Some(WindowAct::Panel));
            lit.push(Lit {
                entry: index,
                dimmed: lamp.dimmed,
                on,
            });
        }
    }
    let apart = hand
        .and_then(|tool| named(tool.label()))
        .filter(|index| lit.iter().all(|lit| lit.entry != *index));
    Look {
        form: tools.form,
        task,
        body,
        letters: tools.letters,
        lit,
        apart,
        aim: match hand {
            None => Aim::Nothing,
            Some(Tool::HeldThing) => Aim::Thing,
            Some(
                Tool::TextBox | Tool::Note | Tool::AttachedFile | Tool::BlackOut | Tool::Measure,
            ) => Aim::Point,
        },
        hidden: tools.hidden,
        steps: around.steps.clone(),
        page: page_field(around.viewer),
        size: size_field(around.viewer, around.display),
    }
}

/// Every place in sight, or where a button may come into sight by itself.
fn in_sight(system: System, form: Form, task: Task, body: Body) -> Vec<Place> {
    match form {
        Form::Small => {
            let layout = layout(system);
            layout
                .row
                .into_iter()
                .chain(layout.foot)
                .chain(layout.for_marked_words)
                .chain(bar(system, task).shown)
                .collect()
        }
        Form::Large => {
            let mut places = ribbon::line();
            if body != Body::Folded {
                for group in ribbon::groups(task) {
                    places.extend(group.large);
                    places.extend(group.small);
                }
            }
            places
        }
    }
}

/// The task whose bar or tab is shown. *Read* for one nobody can choose yet.
pub(crate) fn shown_task(tools: Tools) -> Task {
    if TASKS.contains(&tools.task) {
        tools.task
    } else {
        Task::Read
    }
}

/// Whether a bar stands beneath the row, so that the window gives it a place above the page.
#[must_use]
pub fn has_a_bar(tools: Tools) -> bool {
    tools.form == Form::Small && !tools.hidden && shown_task(tools) != Task::Read
}

impl Tools {
    /// Of the tools that are `on` in a window, the one that is in the hand now: the one taken up since
    /// this was last asked, whose bar comes with it (ADR 10752 points 3 and 5). The window puts down
    /// every other one of `on`.
    pub fn take(&mut self, on: &[Tool]) -> Option<Tool> {
        let before = self.hand;
        let hand = on
            .iter()
            .copied()
            .find(|tool| Some(*tool) != before)
            .or_else(|| on.first().copied());
        self.hand = hand;
        if hand != before
            && let Some(tool) = hand
            && let Some(entry) = named(tool.label()).map(|index| &ENTRIES[index])
            && TASKS.contains(&entry.task)
        {
            self.task = entry.task;
        }
        hand
    }
}

/// The tool in the hand, the older of two put down and the newer one's bar brought.
fn one_in_the_hand(window: &mut WindowState) -> Option<Tool> {
    let measuring = window.showing.measuring.is_on().then_some(Tool::Measure);
    let on: Vec<Tool> = on_the_page(window).into_iter().chain(measuring).collect();
    let hand = window.tools.take(&on);
    if on.len() > 1 {
        if hand == Some(Tool::Measure) {
            window.showing.annotating.put_down();
        } else {
            window.showing.measuring = crate::Measuring::default();
        }
    }
    hand
}

/// The tool that writes on the page or holds what is on it, if one is in the hand.
fn on_the_page(window: &WindowState) -> Option<Tool> {
    let annotating = &window.showing.annotating;
    if annotating.is_arranging() {
        Some(Tool::HeldThing)
    } else if annotating.places_a_note() {
        Some(Tool::Note)
    } else if annotating.is_carrying() {
        Some(Tool::AttachedFile)
    } else if annotating.blacks_out() {
        Some(Tool::BlackOut)
    } else {
        annotating.is_armed().then_some(Tool::TextBox)
    }
}

/// Whichever tool is in the hand.
fn on_the_page_or_measuring(window: &WindowState) -> Option<Tool> {
    on_the_page(window).or(window.showing.measuring.is_on().then_some(Tool::Measure))
}

/// The tool in the hand stays after it is used, until it is put down: a double click on its button
/// (ADR 10752 point 3). Of the tools there are, only the text box and the note put themselves down.
pub fn keep_in_the_hand(window: &mut WindowState) {
    window.showing.annotating.keep();
}

/// What a window says when a tool is put down.
pub const PUT_DOWN: &str = "The tool is put down.";

/// Said where a page's number is asked for and its field is not there: the document asks for a window
/// without tools, or none is open.
pub const NO_PAGE_FIELD: &str = "The field for a page's number is not in the window now.";

/// Whatever is in the hand is put down at once, which is what its button at [`Place::Hand`] does.
/// Answers what the window says, or nothing where nothing was in it.
pub fn put_down(window: &mut WindowState) -> Option<&'static str> {
    on_the_page_or_measuring(window)?;
    window.showing.annotating.put_down();
    window.showing.measuring = crate::Measuring::default();
    Some(PUT_DOWN)
}

/// The row and the bar are hidden, or shown again. Answers how to get them back, since a person
/// who hid them by mistake has no button left to look at.
pub fn show_or_hide(tools: &mut Tools) -> Option<&'static str> {
    tools.hidden = !tools.hidden;
    tools
        .hidden
        .then_some("The tool bar is hidden. Tool Bar in the View menu brings it back.")
}

/// Escape's step back among the tools, one at each press: the tab over the page, the thing being
/// made, the tool, and, where nothing is marked, the bar (ADR 10752 point 4). Answers what the window says, or nothing
/// where there was no step to take and Escape keeps its other meanings.
pub fn step_back(window: &mut WindowState) -> Option<&'static str> {
    if window.presenting.full_screen() || window.warned.is_some() {
        return None;
    }
    let on_the_page = on_the_page(window).is_some();
    let annotating = &mut window.showing.annotating;
    let viewer = &window.viewer;
    back_one_step(
        &mut window.tools,
        &mut window.showing.measuring,
        &mut || on_the_page.then(|| annotating.step_back()),
        &|| crate::menu::Needs::words_are_marked(viewer),
    )
}

/// [`step_back`] for a window that keeps no [`WindowState`]. `give_up` takes one step back in the tool
/// that is on the page: nothing where none is, else whether it gave up a thing begun and kept the tool.
/// `marked` is whether words are marked, asked where the answer matters.
pub fn back_one_step(
    tools: &mut Tools,
    measuring: &mut crate::Measuring,
    give_up: &mut dyn FnMut() -> Option<bool>,
    marked: &dyn Fn() -> bool,
) -> Option<&'static str> {
    if tools.body == Body::OverThePage {
        tools.body = Body::Folded;
        return Some("The tools are folded away again.");
    }
    if measuring.is_on() {
        if measuring.points().is_empty() {
            *measuring = crate::Measuring::default();
            return Some("The measuring tool is put down.");
        }
        measuring.restart();
        return Some("The measuring starts again. Escape once more puts the tool down.");
    }
    if let Some(begun) = give_up() {
        return Some(if begun {
            "The box is given up. Escape once more puts the tool down."
        } else {
            PUT_DOWN
        });
    }
    if has_a_bar(*tools) && !marked() {
        tools.task = Task::Read;
        return Some("The bar is closed.");
    }
    None
}

/// The page's field as `viewer` stands.
fn page_field(viewer: &dyn Answering) -> PageField {
    let Answer::Page {
        index, label, of, ..
    } = viewer.query(Query::CurrentPage)
    else {
        return PageField::default();
    };
    let place = index.saturating_add(1);
    let name = label.map_or_default(|label| as_shown(&label));
    // A name that is the place says it once.
    if name.is_empty() || name == place.to_string() {
        PageField {
            shown: place.to_string(),
            beside: format!("of {of}"),
        }
    } else {
        PageField {
            shown: name,
            beside: format!("({place} of {of})"),
        }
    }
}

/// A page's name as a field shows it: one line, with nothing in it that directs the text.
fn as_shown(label: &str) -> String {
    crate::untrusted::said(
        &crate::documents::one_line(label),
        crate::untrusted::SENTENCE_BYTES,
    )
}

/// What the page's field tells a person who rests on it.
pub const PAGE_TIP: &str = "The page shown. Type a number, or the name this document gives a page, and press \
     Enter. Where both fit, the name wins.";

/// What the size's field tells a person who rests on it.
pub const SIZE_TIP: &str = "How large the page is shown. Type a number, or choose from the list. 100% is its \
     size on paper.";

/// What the choice of the task tells a person who rests on it.
pub const TASK_TIP: &str =
    "What you want to do. It brings the tools for it, and changes nothing else.";

/// What a task's own entry in that choice tells.
#[must_use]
pub const fn task_tip(task: Task) -> &'static str {
    match task {
        Task::Read => "Shows no tools but the row, and leaves the room to the page.",
        _ => ribbon::tab_tip(task),
    }
}

/// The page a person typed into the field means: the page of that name, or else the page at that
/// place (§12.4.2: "Page labels and page indices need not coincide").
///
/// # Errors
///
/// The sentence a person reads where the document has no such page. The page does not move.
pub fn page_typed(viewer: &dyn Answering, typed: &str) -> Result<Command, String> {
    let wanted = typed.trim();
    let Answer::Count(of) = viewer.query(Query::PageCount) else {
        return Err("No document is open.".to_owned());
    };
    let to = |index| Ok(Command::GoTo(PageTarget::Index(index)));
    if wanted.is_empty() {
        return Err(format!("Type a page from 1 to {of}."));
    }
    let mut in_other_letters = None;
    for index in 0..of {
        if let Answer::Label(label) = viewer.query(Query::PageLabel(index)) {
            let name = as_shown(&label);
            if name == wanted {
                return to(index);
            }
            if in_other_letters.is_none() && name.to_lowercase() == wanted.to_lowercase() {
                in_other_letters = Some(index);
            }
        }
    }
    if let Some(index) = in_other_letters {
        return to(index);
    }
    match wanted.parse::<usize>() {
        Ok(place) if (1..=of).contains(&place) => to(place.saturating_sub(1)),
        _ if of == 1 => Err(format!(
            "There is no page “{wanted}”: this document has one page."
        )),
        _ => Err(format!(
            "There is no page “{wanted}”: this document has {of} pages."
        )),
    }
}

/// The sizes the field's list offers, by name.
pub const SIZES: [(&str, Zoom); 10] = [
    ("Fit Page", Zoom::FitPage),
    ("Fit Width", Zoom::FitWidth),
    ("Actual Size", Zoom::Scale(ACTUAL_SIZE)),
    ("50%", Zoom::Scale(ACTUAL_SIZE * 0.5)),
    ("75%", Zoom::Scale(ACTUAL_SIZE * 0.75)),
    ("125%", Zoom::Scale(ACTUAL_SIZE * 1.25)),
    ("150%", Zoom::Scale(ACTUAL_SIZE * 1.5)),
    ("200%", Zoom::Scale(ACTUAL_SIZE * 2.0)),
    ("300%", Zoom::Scale(ACTUAL_SIZE * 3.0)),
    ("400%", Zoom::Scale(ACTUAL_SIZE * 4.0)),
];

/// The least and the greatest size that can be typed, in hundredths of the actual size.
///
/// **A choice**: a page at one hundredth is a dot, and at 6400 a comma fills the window. The page
/// is drawn at any size between, whole or as the window shows it.
const TYPED: std::ops::RangeInclusive<f32> = 1.0..=6400.0;

/// The size's field as `viewer` stands, on a display of `display` device pixels for each logical
/// one.
fn size_field(viewer: &dyn Answering, display: f32) -> SizeField {
    let Answer::View(view) = viewer.query(Query::View) else {
        return SizeField::default();
    };
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(view.page)) else {
        return SizeField::default();
    };
    let hundredths = (geometry.scale / display / ACTUAL_SIZE * 100.0).round();
    if !hundredths.is_finite() {
        return SizeField::default();
    }
    let fits = match view.zoom {
        Zoom::FitPage => " · Fit Page",
        Zoom::FitWidth => " · Fit Width",
        Zoom::FitHeight => " · Fit Height",
        Zoom::Scale(_) | Zoom::In | Zoom::Out => "",
    };
    let chosen = SIZES.iter().position(|(_, size)| match (size, view.zoom) {
        (Zoom::Scale(size), Zoom::Scale(now)) => (size - now).abs() < 0.001,
        (size, now) => *size == now,
    });
    SizeField {
        shown: format!("{hundredths:.0}%{fits}"),
        chosen,
    }
}

/// The size a person typed into the field means: a name of [`SIZES`], or a number with or without
/// its sign for hundredths.
///
/// # Errors
///
/// The sentence a person reads where it is neither. The size does not change.
pub fn size_typed(typed: &str) -> Result<Command, String> {
    let wanted = typed.trim();
    let zoomed = |zoom| Ok(Command::Zoom { zoom, at: None });
    // The field's own words, untouched, are the way of fitting they end in.
    let name = wanted
        .rsplit_once('·')
        .map_or(wanted, |(_, name)| name.trim());
    if let Some((_, zoom)) = SIZES
        .iter()
        .find(|(label, _)| label.eq_ignore_ascii_case(name))
    {
        return zoomed(*zoom);
    }
    let number = wanted.trim_end_matches('%').trim_end().replace(',', ".");
    match number.parse::<f32>() {
        Ok(hundredths) if TYPED.contains(&hundredths) => {
            zoomed(Zoom::Scale(hundredths / 100.0 * ACTUAL_SIZE))
        }
        _ => Err(format!(
            "“{wanted}” is no size: type a number from {} to {}, like 125.",
            TYPED.start(),
            TYPED.end()
        )),
    }
}
