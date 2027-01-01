//! The row of buttons, the bar of the task beneath it, and the two fields a person types into: what
//! `viewer_host::tools` says of them, as the values the C++ side builds widgets from (ADRs 10757,
//! 11164).

use pdf_render::{Path, PathCommand};
use viewer_host::menu::{ENTRIES, Entry, Needs, Submenu, Task};
use viewer_host::past::Steps;
use viewer_host::picture::{PictureSize, picture};
use viewer_host::ribbon::{self, Letters};
use viewer_host::tools::{self, Aim, Body, Form, Place, TASKS};

use crate::bridge::ffi::{QtCommandEntry, QtToolPlace, QtTools};
use crate::keys;

use super::Host;

/// How the C++ side is told what a [`Place`] is; `cpp/tools.h`'s `Kind` is the other half.
const COMMAND: u8 = 0;
const MENU: u8 = 1;
const PAGE: u8 = 2;
const SIZE: u8 = 3;
const TASK: u8 = 4;
const HAND: u8 = 5;
const LINE: u8 = 6;
const SPACE: u8 = 7;
const FILE: u8 = 8;
const TABS: u8 = 9;
const SEARCH: u8 = 10;

impl Host {
    /// The entry of [`ENTRIES`] at `index` as a menu or a button shows it now.
    pub(super) fn entry_shown(&self, index: usize, entry: &Entry) -> QtCommandEntry {
        let (key, held) = entry
            .chord(keys::SYSTEM)
            .map_or((0, viewer_host::Modifiers::NONE), |(key, held)| {
                (keys::code(key), held)
            });
        let checked = entry.checked(keys::SYSTEM, &self.state);
        let dimmed = entry.dimmed(&self.state);
        let within = |said: fn(&Submenu) -> &'static str| entry.within.map_or("", said).to_owned();
        QtCommandEntry {
            index,
            within: within(|submenu| submenu.label),
            within_tip: within(|submenu| submenu.tip),
            line: entry.line,
            label: entry.label.to_owned(),
            tip: dimmed.map_or_else(
                || entry.tip_with(&self.steps_of(entry)).into_owned(),
                str::to_owned,
            ),
            enabled: dimmed.is_none(),
            key,
            shift: held.shift,
            ctrl: held.ctrl,
            alt: held.alt,
            checkable: checked.is_some(),
            checked: checked.unwrap_or(false),
        }
    }

    /// The same in a menu, where *Undo* and *Redo* say in their name what they do.
    pub(super) fn entry_in_a_menu(&self, index: usize, entry: &Entry) -> QtCommandEntry {
        QtCommandEntry {
            label: entry.label_with(&self.steps_of(entry)).into_owned(),
            ..self.entry_shown(index, entry)
        }
    }

    /// What `entry` would take back or do again in the document in front, where it is *Undo* or
    /// *Redo*. The other entries do not ask, and there are some two hundred of them.
    fn steps_of(&self, entry: &Entry) -> Steps {
        if matches!(entry.needs, Needs::ToUndo | Needs::ToRedo) {
            Steps::of(&self.state.viewer, self.state.documents.focused())
        } else {
            Steps::default()
        }
    }

    /// Whether what the tools show is another thing than when this was last asked; the window's
    /// state is where a tool taken up brings its bar (`viewer_host::tools::look`).
    pub(super) fn tools_moved(&mut self) -> bool {
        let panel = self.chrome().other_windows;
        let now = tools::look(&mut self.state, keys::SYSTEM, self.scale, panel);
        if self.look.as_ref() == Some(&now) {
            return false;
        }
        let hidden = self.look.as_ref().is_some_and(|look| look.hidden);
        if now.hidden != hidden {
            self.update.window = true;
        }
        if now.aim != self.look.as_ref().map_or(Aim::Nothing, |look| look.aim) {
            self.update.cursor = true;
        }
        self.look = Some(now);
        true
    }

    /// The places of the row.
    fn row_places() -> Vec<Place> {
        tools::layout(keys::SYSTEM).row
    }

    /// `place` as a value.
    pub(super) fn placed(&self, place: Place) -> QtToolPlace {
        let mut said = QtToolPlace {
            kind: SPACE,
            words: false,
            label: String::new(),
            tip: String::new(),
            entries: Vec::new(),
        };
        match place {
            Place::Command(index) => {
                let entry = &ENTRIES[index];
                said.kind = COMMAND;
                said.words = !tools::stands_without_words(entry);
                entry.label.clone_into(&mut said.label);
                entry.tip.clone_into(&mut said.tip);
                said.entries.push(self.entry_shown(index, entry));
            }
            Place::Menu(menu) => {
                said.kind = MENU;
                said.words = true;
                menu.label.clone_into(&mut said.label);
                menu.tip.clone_into(&mut said.tip);
                said.entries = self.menu_inside(menu.label);
            }
            Place::Page => {
                said.kind = PAGE;
                "Page".clone_into(&mut said.label);
                tools::PAGE_TIP.clone_into(&mut said.tip);
            }
            Place::Size => {
                said.kind = SIZE;
                "Size".clone_into(&mut said.label);
                tools::SIZE_TIP.clone_into(&mut said.tip);
            }
            Place::Task => {
                said.kind = TASK;
                "Tools".clone_into(&mut said.label);
                tools::TASK_TIP.clone_into(&mut said.tip);
            }
            Place::Hand => said.kind = HAND,
            Place::Line => said.kind = LINE,
            Place::File => {
                said.kind = FILE;
                said.words = true;
                Task::File.title().clone_into(&mut said.label);
                tools::task_tip(Task::File).clone_into(&mut said.tip);
            }
            Place::Tabs => {
                said.kind = TABS;
                "Tools".clone_into(&mut said.label);
                tools::TASK_TIP.clone_into(&mut said.tip);
            }
            Place::Search => {
                said.kind = SEARCH;
                "Find a Command".clone_into(&mut said.label);
                "Find a Command…".clone_into(&mut said.tip);
            }
            Place::Space => {}
        }
        said
    }

    /// What the menu inside a heading's called `label` holds.
    pub(crate) fn menu_inside(&self, label: &str) -> Vec<QtCommandEntry> {
        ENTRIES
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.within.is_some_and(|menu| menu.label == label))
            .map(|(index, entry)| self.entry_in_a_menu(index, entry))
            .collect()
    }

    /// What stands in the row, from left to right.
    pub(crate) fn tool_row(&self) -> Vec<QtToolPlace> {
        let places = Self::row_places();
        places.into_iter().map(|place| self.placed(place)).collect()
    }

    /// The task whose bar or tab is shown.
    pub(super) fn shown_task(&self) -> Task {
        self.look
            .as_ref()
            .map_or(self.state.tools.task, |look| look.task)
    }

    /// What stands in the bar of the task chosen, or `behind` its *more*.
    pub(crate) fn tool_bar(&self, behind: bool) -> Vec<QtToolPlace> {
        let bar = tools::bar(keys::SYSTEM, self.shown_task());
        let places = if behind { bar.behind } else { bar.shown };
        places.into_iter().map(|place| self.placed(place)).collect()
    }

    /// Which places of the row, or of the bar, stay in sight in `room` pixels.
    pub(crate) fn tools_fit(&self, row: bool, widths: &[i32], room: i32, more: i32) -> Vec<bool> {
        let places = if row {
            Self::row_places()
        } else {
            tools::bar(keys::SYSTEM, self.shown_task()).shown
        };
        tools::fit(&places, widths, room, more)
    }

    /// What the buttons and the two fields show now.
    pub(crate) fn tools_look(&self) -> QtTools {
        let Some(look) = self.look.as_ref() else {
            return QtTools {
                large: false,
                tab: 0,
                body: 0,
                letters: 0,
                task: 0,
                lit: Vec::new(),
                apart: Vec::new(),
                aim: 0,
                page: String::new(),
                of: String::new(),
                size: String::new(),
                chosen: -1,
            };
        };
        QtTools {
            large: look.form == Form::Large,
            tab: ribbon::tabs()
                .position(|task| task == look.task)
                .unwrap_or_default(),
            body: match look.body {
                Body::Open => 0,
                Body::Folded => 1,
                Body::OverThePage => 2,
            },
            letters: match look.letters {
                Letters::Hidden => 0,
                Letters::Tabs => 1,
                Letters::Commands => 2,
            },
            task: TASKS
                .iter()
                .position(|task| *task == look.task)
                .unwrap_or_default(),
            lit: look
                .lit
                .iter()
                .map(|lit| QtCommandEntry {
                    checked: lit.on,
                    ..self.entry_shown(lit.entry, &ENTRIES[lit.entry])
                })
                .collect(),
            apart: look
                .apart
                .iter()
                .map(|index| self.entry_shown(*index, &ENTRIES[*index]))
                .collect(),
            aim: match look.aim {
                Aim::Nothing => 0,
                Aim::Point => 1,
                Aim::Thing => 2,
            },
            page: look.page.shown.clone(),
            of: look.page.beside.clone(),
            size: look.size.shown.clone(),
            chosen: look
                .size
                .chosen
                .and_then(|at| i32::try_from(at).ok())
                .unwrap_or(-1),
        }
    }

    /// The tasks a person can choose, each followed by what choosing it does.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn tasks(&self) -> Vec<String> {
        TASKS
            .iter()
            .flat_map(|task| [task.title().to_owned(), tools::task_tip(*task).to_owned()])
            .collect()
    }

    /// A person chose the task at `index` of [`Self::tasks`].
    pub(crate) fn choose_task(&mut self, index: usize) {
        if let Some(task) = TASKS.get(index) {
            self.state.tools.task = *task;
        }
    }

    /// The sizes the field offers.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn sizes(&self) -> Vec<String> {
        tools::SIZES
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    /// A person typed a page into the field: turned to, and nothing answered, or the sentence that
    /// says why there is none.
    pub(crate) fn type_page(&mut self, typed: &str) -> String {
        let meant = tools::page_typed(&self.state.viewer, typed);
        self.typed(meant)
    }

    /// A person typed a size into its field, or chose one from its list, answered as
    /// [`Self::type_page`] is.
    pub(crate) fn type_size(&mut self, typed: &str) -> String {
        self.typed(tools::size_typed(typed))
    }

    fn typed(&mut self, meant: Result<viewer_core::Command, String>) -> String {
        match meant {
            Ok(command) => {
                self.dispatch(command);
                String::new()
            }
            Err(said) => {
                self.say(&said);
                said
            }
        }
    }

    /// The tool of the entry at `index` is taken up and stays in the hand after each use: a double
    /// click on its button, whose first click may have put it down.
    pub(crate) fn keep_the_tool(&mut self, index: usize) {
        if !self.state.showing.annotating.is_armed() {
            self.choose_command(index);
        }
        tools::keep_in_the_hand(&mut self.state);
        if self.state.showing.annotating.is_armed() {
            self.say("The tool stays until you put it down with Escape.");
        }
    }

    /// Whatever is in the hand is put down: the button that shows it was pressed.
    pub(crate) fn put_the_tool_down(&mut self) {
        if let Some(said) = tools::put_down(&mut self.state) {
            self.say(said);
            self.update.chrome = true;
        }
    }

    /// The picture of the command called `label` in the square of the row, or in the `large` one of
    /// the ribbon ([`PictureSize`]), as runs of a step and its coordinates: 0 begins a figure and 1 draws a line, each to a point, 2 is a
    /// cubic Bézier curve of three points, 3 closes, and what follows a 4 is red. Empty where there
    /// is none.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn tool_picture(&self, label: &str, large: bool, right_to_left: bool) -> Vec<f32> {
        picture_steps(label, large, right_to_left)
    }
}

/// What [`Host::tool_picture`] states, for a window without a document too.
pub(crate) fn picture_steps(label: &str, large: bool, right_to_left: bool) -> Vec<f32> {
    let size = if large {
        PictureSize::Ribbon
    } else {
        PictureSize::Row
    };
    let mut steps = Vec::new();
    let states = |steps: &mut Vec<f32>, path: &Path| {
        for command in path.commands() {
            match *command {
                PathCommand::MoveTo(to) => steps.extend([0.0, to.x, to.y]),
                PathCommand::LineTo(to) => steps.extend([1.0, to.x, to.y]),
                PathCommand::CurveTo(a, b, to) => {
                    steps.extend([2.0, a.x, a.y, b.x, b.y, to.x, to.y]);
                }
                PathCommand::Close => steps.push(3.0),
            }
        }
    };
    if let Some(picture) = picture(label) {
        let shapes = picture.shapes(size, right_to_left);
        states(&mut steps, &shapes.ink);
        if let Some(red) = &shapes.destructive {
            steps.push(4.0);
            states(&mut steps, red);
        }
    }
    steps
}
