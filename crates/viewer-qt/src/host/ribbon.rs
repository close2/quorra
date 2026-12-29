//! The tools in their large form: what `viewer_host::ribbon` says of them, as the values the C++
//! side builds widgets from (ADRs 11127, 11188).

use viewer_host::menu::{ENTRIES, Task};
use viewer_host::ribbon::{self, Group, Press, Reach, Shape, Step, Widths};
use viewer_host::tools::{self, Place};

use crate::bridge::ffi::{QtGroup, QtReach, QtRibbonStep, QtTabLine, QtToolPlace};
use crate::keys;

use super::Host;

/// The words beneath a large picture ([`ribbon::in_two_lines`]).
pub(crate) fn in_two_lines(label: &str) -> String {
    ribbon::in_two_lines(label)
}

/// The tab at `tab`, which the C++ side counts as [`ribbon::tabs`] does.
fn task_at(tab: usize) -> Option<Task> {
    ribbon::tabs().nth(tab)
}

/// `reach` with its `letter`.
fn reached(reach: Reach, letter: String) -> QtReach {
    let (kind, index, menu) = match reach {
        Reach::Place(Place::Command(index)) => (0, index, ""),
        Reach::Group(at) => (1, at, ""),
        Reach::Place(Place::Menu(menu)) => (2, 0, menu.label),
        // `ribbon::letters` gives a letter to commands and menus alone.
        Reach::Place(_) => (2, 0, ""),
    };
    QtReach {
        letter,
        kind,
        index,
        menu: menu.to_owned(),
    }
}

impl Host {
    fn all_placed(&self, places: &[Place]) -> Vec<QtToolPlace> {
        places.iter().map(|place| self.placed(*place)).collect()
    }

    /// What stands in the line of tabs, from its start to its end.
    pub(crate) fn ribbon_line(&self) -> Vec<QtToolPlace> {
        self.all_placed(&ribbon::line())
    }

    /// The tabs, each followed by what it is for.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn ribbon_tabs(&self) -> Vec<String> {
        ribbon::tabs()
            .flat_map(|task| [task.title().to_owned(), tools::task_tip(task).to_owned()])
            .collect()
    }

    /// The groups of the tab at `tab`.
    pub(crate) fn ribbon_groups(&self, tab: usize) -> Vec<QtGroup> {
        let groups = task_at(tab).map_or_else(Vec::new, ribbon::groups);
        let pictured = |group: &Group| match group.first() {
            Some(Place::Command(index)) => ENTRIES[index].label,
            Some(Place::Menu(menu)) => menu.label,
            _ => group.name,
        };
        groups
            .iter()
            .map(|group| QtGroup {
                name: group.name.to_owned(),
                pictured: pictured(group).to_owned(),
                large: self.all_placed(&group.large),
                small: self.all_placed(&group.small),
                behind: self.all_placed(&group.behind),
                whole: self.all_placed(&group.as_menu()),
            })
            .collect()
    }

    /// What *File* opens, with the places of the line there is no room for.
    pub(crate) fn ribbon_file(&self, lost: &[usize]) -> Vec<QtToolPlace> {
        let line = ribbon::line();
        let lost: Vec<Place> = lost
            .iter()
            .filter_map(|at| line.get(*at).copied())
            .collect();
        self.all_placed(&ribbon::file_menu(&lost))
    }

    /// What stays of the line of tabs in `room` pixels.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn ribbon_fit_line(&self, widths: &[i32], one_tab: i32, room: i32) -> QtTabLine {
        let line = ribbon::fit_line(widths, one_tab, room);
        QtTabLine {
            one_tab: line.one_tab,
            stays: line.stays,
        }
    }

    /// The shape of each group, whose three widths stand one after another in `widths`.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn ribbon_fit(&self, widths: &[i32], room: i32, more: i32) -> Vec<u8> {
        let (groups, _) = widths.as_chunks::<3>();
        let groups: Vec<Widths> = groups
            .iter()
            .map(|&[large, small, one]| Widths { large, small, one })
            .collect();
        ribbon::fit(&groups, room, more)
            .into_iter()
            .map(|shape| match shape {
                Shape::Large => 0,
                Shape::Small => 1,
                Shape::One => 2,
                Shape::More => 3,
            })
            .collect()
    }

    /// The tab at `tab` was pressed.
    pub(crate) fn press_tab(&mut self, tab: usize) {
        if let Some(said) = task_at(tab).and_then(|task| ribbon::tab_pressed(&mut self.state, task))
        {
            self.say(said);
        }
    }

    /// The tab at `tab` was reached with the arrows.
    pub(crate) fn reach_tab(&mut self, tab: usize) {
        if let Some(task) = task_at(tab) {
            ribbon::tab_reached(&mut self.state, task);
        }
    }

    /// The letters of *File* and of the tabs.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn ribbon_tab_letters(&self) -> Vec<String> {
        std::iter::once(Task::File)
            .chain(ribbon::tabs())
            .map(|task| task.letter().to_string())
            .collect()
    }

    /// The letters of what is in the open tab.
    pub(crate) fn ribbon_letters(&self) -> Vec<QtReach> {
        ribbon::letters(self.shown_task())
            .into_iter()
            .map(|(reach, letter)| reached(reach, letter.to_string()))
            .collect()
    }

    /// A key before anything else in the window has it; a command it chooses is done.
    pub(crate) fn ribbon_key(
        &mut self,
        press: u8,
        code: u32,
        alt: bool,
        place: u8,
        position: u32,
    ) -> QtRibbonStep {
        let press = match press {
            0 => Press::Alt,
            1 => Press::AltReleased,
            2 => Press::Escape,
            3 => keys::letter(code, place, position)
                .map_or(Press::Other, |letter| Press::Letter(letter, alt)),
            _ => Press::Other,
        };
        let mut said = QtRibbonStep {
            taken: true,
            file: false,
            opens: Vec::new(),
        };
        match ribbon::press(&mut self.state, press) {
            Step::Pass => said.taken = false,
            Step::Taken => {}
            Step::File => said.file = true,
            Step::Choose(Reach::Place(Place::Command(index))) => self.choose_command(index),
            Step::Choose(reach) => said.opens.push(reached(reach, String::new())),
        }
        said
    }

    /// Ctrl+F1: whether the ribbon took it.
    pub(crate) fn ribbon_fold(&mut self) -> bool {
        ribbon::fold_key(&mut self.state)
    }

    /// Letters, and groups over the page, are put away.
    pub(crate) fn put_the_ribbon_away(&mut self) {
        ribbon::put_away(&mut self.state);
    }
}
