//! The row of tools above the page in this window, and the bar of a task beneath it (ADRs 10752, 10761,
//! 11297).
//!
//! What stands where, what is lit, which tool is in the hand and what a typed page means are
//! [`viewer_host::tools`]'s, and the shapes are [`viewer_ui::chrome::ToolStrip`]'s. What is here is this
//! window's half: the row's room, the pointer and the keyboard on it, and the lists its buttons open.
//!
//! **The row is above everything**, over the whole width, and has its room before page one is drawn, so
//! the page is never moved for it. The bar lies over the page's top until the page moves anyway, as the
//! line beneath it does (ADR 11296).

use std::time::{Duration, Instant};

use viewer_accessibility::Asked;
use viewer_core::Command;
use viewer_host::command_search::chord_words;
use viewer_host::menu::{Does, ENTRIES, Entry, Submenu};
use viewer_host::tools::{
    Aim, Around, Lamp, Look, PUT_DOWN, Place, SIZES, TASKS, Tool, Tools, back_one_step, bar,
    has_a_bar, layout, look_of, page_typed, show_or_hide, size_typed,
};
use viewer_host::{WindowAct, tell};
use viewer_ui::chrome::{
    ContextCard, ContextLine, ContextLineDoes, StripPlace, TOOLS_HEIGHT, ToolPart, ToolStrip,
    TypedField,
};
use viewer_ui::winit_input::SYSTEM;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use crate::context_menu::OpenMenu;
use crate::typing::Drawing;

/// How long the pointer rests on a button before the words about it come: long enough that a pointer on
/// its way elsewhere brings none. **A choice**, and what the two toolkits wait for theirs.
const RESTS: Duration = Duration::from_millis(500);

/// The longest between the two presses of a double click. **A choice**: winit states no such time, and
/// this is the one the desktops begin with.
const DOUBLE: Duration = Duration::from_millis(400);

/// Which of the two strips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Strip {
    /// The row over the whole width.
    Row,
    /// The bar of the task.
    Bar,
}

/// How much of the strips a frame has, so that page one waits for none of it (ADR 11297).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawn {
    /// Nothing, while the document is still opening: a ground with no page beneath it would be a
    /// blank frame in front of page one, and would count as the first present, which the command
    /// line's later documents and the accessibility tree wait for.
    Nothing,
    /// The ground alone, on the frame that brings page one or says why there is none.
    Ground,
    /// The tools, on every frame after it.
    Tools,
}

/// What this window keeps of its tools between two frames.
#[derive(Debug, Default)]
pub(crate) struct ToolState {
    /// The task, whether the tools are hidden, and the tool that was in the hand.
    pub(crate) tools: Tools,
    /// The tool in the hand now.
    hand: Option<Tool>,
    /// Whether the text box stays in the hand after it is used.
    pub(crate) kept: bool,
    /// The field one is typing into.
    typed: Option<TypedField>,
    /// What the keyboard is on.
    chosen: Option<(Strip, ToolPart)>,
    /// What the pointer is on, and since when.
    over: Option<(Strip, ToolPart, Instant)>,
    /// Whether the words about it stand.
    told: bool,
    /// The last button pressed, by which a second press soon after is a double click.
    pressed: Option<(ToolPart, Instant)>,
}

impl ToolState {
    /// Whether the keyboard is on the tools or in one of their fields.
    pub(crate) const fn has_the_keyboard(&self) -> bool {
        self.chosen.is_some() || self.typed.is_some()
    }
}

/// Whether this window has `entry`: its tools have the one form.
fn has(entry: &Entry) -> bool {
    !matches!(entry.does, Does::Tools(_) | Does::FoldTools)
        && entry.acts(SYSTEM) != Some(WindowAct::FitControls)
}

impl App {
    /// Whether the row stands: not where the person hid it, the document asked for none (Table 147's
    /// `/HideToolbar`) or a presentation is up.
    fn tools_shown(&self) -> bool {
        !self.tool_state.tools.hidden && self.presenting.chrome().tool_bar
    }

    /// How tall the row is, in device pixels: whole ones, since the page begins beneath it.
    pub(crate) fn tools_height(&self) -> f32 {
        match self.window() {
            Some((_, _, scale)) if self.tools_shown() => (TOOLS_HEIGHT * scale).ceil(),
            _ => 0.0,
        }
    }

    /// How tall the bar of the task is, in device pixels: nothing where the task has none.
    pub(crate) fn bar_height(&self) -> f32 {
        if has_a_bar(self.tool_state.tools) {
            self.tools_height()
        } else {
            0.0
        }
    }

    /// What the tools show now.
    fn tools_look(&self) -> Look {
        let lamp = |entry: &Entry| Lamp {
            dimmed: self.command_dimmed(entry),
            on: self.command_is_on(entry),
        };
        let around = Around {
            viewer: &self.viewer,
            steps: self.steps(),
            display: self.window().map_or(1.0, |(_, _, scale)| scale),
            panel: self.panel.shown,
        };
        look_of(
            &self.tool_state.tools,
            self.tool_state.hand,
            SYSTEM,
            &around,
            &lamp,
        )
    }

    /// The row or the bar as it stands.
    fn strip_of<'a>(&'a self, strip: Strip, look: &'a Look) -> ToolStrip<'a> {
        let state = &self.tool_state;
        let of_it =
            |at: Option<(Strip, ToolPart)>| at.and_then(|(on, part)| (on == strip).then_some(part));
        let (name, places, more) = match strip {
            Strip::Row => ("Tools", layout(SYSTEM).row, true),
            Strip::Bar => {
                let bar = bar(SYSTEM, look.task);
                (look.task.title(), bar.shown, !bar.behind.is_empty())
            }
        };
        ToolStrip {
            name,
            places,
            more,
            look,
            typed: state.typed.as_ref().filter(|_| strip == Strip::Row),
            chosen: of_it(state.chosen),
            over: of_it(state.over.map(|(on, part, _)| (on, part))),
        }
    }

    /// Where the row or the bar stands; nowhere while it is not shown.
    fn strip_place(&self, strip: Strip) -> Option<StripPlace> {
        let (width, _, scale) = self.window()?;
        if !self.tools_shown() {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width and a panel's in pixels, which are thousands"
        )]
        let (width, inset) = (width as f32, self.inset() as f32);
        match strip {
            Strip::Row => Some(StripPlace {
                left: 0.0,
                top: 0.0,
                width,
                scale,
            }),
            Strip::Bar => has_a_bar(self.tool_state.tools).then(|| StripPlace {
                left: inset,
                top: self.above_the_bar(scale),
                width: (width - inset).max(1.0),
                scale,
            }),
        }
    }

    /// How much of the row and the bar the next frame has.
    pub(crate) fn tools_drawn(&self) -> Drawn {
        if self.launched {
            Drawn::Tools
        } else if self.opening.is_some() {
            Drawn::Nothing
        } else {
            Drawn::Ground
        }
    }

    /// The row and the bar, in the order they are drawn.
    pub(crate) fn tools_list(
        &self,
        strip: Strip,
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let place = self.strip_place(strip)?;
        match self.tools_drawn() {
            Drawn::Nothing => return None,
            Drawn::Ground => return Some(ToolStrip::ground(place, (width, height))),
            Drawn::Tools => {}
        }
        let look = self.tools_look();
        Some(
            self.strip_of(strip, &look)
                .draw(chrome, place, (width, height)),
        )
    }

    /// The words about the button the pointer rests on or the keyboard is on.
    pub(crate) fn tip_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        if self.context_menu.is_some() {
            return None;
        }
        let state = &self.tool_state;
        let rests = state.over.filter(|_| state.told);
        let refused = state
            .typed
            .as_ref()
            .filter(|typed| typed.refused.is_some())
            .map(|typed| (Strip::Row, ToolPart::At(typed.place)));
        let (strip, part) = refused
            .or(state.chosen.filter(|_| state.typed.is_none()))
            .or(rests.map(|(strip, part, _)| (strip, part)))?;
        let look = self.tools_look();
        self.strip_of(strip, &look).draw_tip(
            part,
            self.chrome.as_ref()?,
            self.strip_place(strip)?,
            (width, height),
        )
    }

    /// What the pointer over the page shows of the tool in the hand.
    pub(crate) fn aim(&self) -> Aim {
        match self.tool_state.hand {
            None => Aim::Nothing,
            Some(Tool::HeldThing) => Aim::Thing,
            Some(
                Tool::TextBox | Tool::Note | Tool::AttachedFile | Tool::BlackOut | Tool::Measure,
            ) => Aim::Point,
        }
    }

    // ---------------------------------------------------------------------------------------------
    // The tool in the hand.
    // ---------------------------------------------------------------------------------------------

    /// Looks which tool is in the hand, after anything that takes one up or puts it down: one taken up
    /// brings its bar and puts the older one down (ADR 10752 points 3 and 5).
    pub(crate) fn mind_the_tools(&mut self) {
        let on: Vec<Tool> = [
            (self.arranging.is_arranging(), Tool::HeldThing),
            (self.arranging.is_carrying(), Tool::AttachedFile),
            (self.arranging.places_a_note(), Tool::Note),
            (self.arranging.blacks_out(), Tool::BlackOut),
            (self.drawing.is_some(), Tool::TextBox),
            (self.measuring.is_on(), Tool::Measure),
        ]
        .into_iter()
        .filter_map(|(on, tool)| on.then_some(tool))
        .collect();
        let hand = self.tool_state.tools.take(&on);
        if hand != std::mem::replace(&mut self.tool_state.hand, hand) {
            self.redraw();
        }
        if on.len() > 1 {
            if hand != Some(Tool::TextBox) {
                self.drawing = None;
            }
            if !matches!(
                hand,
                Some(Tool::HeldThing | Tool::AttachedFile | Tool::Note | Tool::BlackOut)
            ) {
                self.arranging.put_down();
            }
            if hand != Some(Tool::Measure) {
                self.stop_measuring();
            }
        }
        if self.drawing.is_none() {
            self.tool_state.kept = false;
        }
    }

    /// The measuring tool is put down, and what it measured is said no longer.
    fn stop_measuring(&mut self) {
        self.measuring = viewer_host::Measuring::default();
        self.measured.clear();
        self.retitle();
    }

    /// Whatever is in the hand is put down at once.
    fn put_the_tool_down(&mut self) {
        self.drawing = None;
        self.arranging.put_down();
        if self.measuring.is_on() {
            self.stop_measuring();
        }
        self.mind_the_tools();
        tell!("note: {PUT_DOWN}");
    }

    /// Escape's step back among the tools (ADR 10752 point 4). Whether there was one to take.
    pub(crate) fn step_back_in_the_tools(&mut self) -> bool {
        if self.presenting.full_screen() || self.still_drawing.is_some() {
            return false;
        }
        let marked = self.words_are_marked();
        let measuring = self.measuring.is_on();
        let (drawing, arranging) = (&mut self.drawing, &mut self.arranging);
        let said = back_one_step(
            &mut self.tool_state.tools,
            &mut self.measuring,
            &mut || match drawing {
                Some(Drawing::From(_)) => {
                    *drawing = Some(Drawing::Armed);
                    Some(true)
                }
                Some(Drawing::Armed) => {
                    *drawing = None;
                    Some(false)
                }
                None if arranging.is_arranging()
                    || arranging.is_carrying()
                    || arranging.places_a_note()
                    || arranging.blacks_out() =>
                {
                    Some(arranging.step_back())
                }
                None => None,
            },
            &|| marked,
        );
        let Some(said) = said else {
            return false;
        };
        tell!("note: {said}");
        if measuring {
            self.measured.clear();
            self.retitle();
        }
        self.mind_the_tools();
        self.redraw();
        true
    }

    /// *Tool Bar*: the row hidden or shown again. The page moves with it, since a person asked for that.
    pub(crate) fn show_or_hide_the_tools(&mut self) {
        self.tool_state.typed = None;
        self.tool_state.chosen = None;
        self.tool_state.over = None;
        if show_or_hide(&mut self.tool_state.tools).is_some() {
            tell!("note: the tool bar is hidden: Tool Bar under Find a Command brings it back");
        }
        self.settle_the_room(false);
        self.redraw();
    }

    // ---------------------------------------------------------------------------------------------
    // The pointer.
    // ---------------------------------------------------------------------------------------------

    /// What of the tools is at `at`: `Some((_, None))` between two buttons, and nothing beside them.
    pub(crate) fn tool_at(&self, at: (f32, f32)) -> Option<(Strip, Option<ToolPart>)> {
        let chrome = self.chrome.as_ref()?;
        let look = self.tools_look();
        // The find bar lies over the bar's place, never over the row.
        [Strip::Row, Strip::Bar].into_iter().find_map(|strip| {
            let place = self.strip_place(strip)?;
            let part = self.strip_of(strip, &look).part_at(at, chrome, place)?;
            Some((strip, part))
        })
    }

    /// The pointer moved. Whether it is on the tools.
    pub(crate) fn pointed_at_the_tools(&mut self) -> bool {
        let landed = self.tool_at(crate::app::at(self.cursor));
        let over = landed.and_then(|(strip, part)| part.map(|part| (strip, part)));
        let was = self.tool_state.over.map(|(strip, part, _)| (strip, part));
        if over != was {
            self.tool_state.over = over.map(|(strip, part)| (strip, part, Instant::now()));
            // From one button to the next the words go along, as in every program.
            self.tool_state.told &= over.is_some();
            self.redraw();
        }
        if landed.is_some()
            && let Some(state) = self.state.as_ref()
        {
            let field = matches!(over, Some((_, ToolPart::At(Place::Page | Place::Size))));
            state.window.set_cursor(if field {
                winit::window::CursorIcon::Text
            } else {
                winit::window::CursorIcon::Default
            });
        }
        landed.is_some()
    }

    /// Puts up the words about the button the pointer rests on, once it has rested long enough, or
    /// answers when that is.
    pub(crate) fn look_at_the_tip(&mut self) -> Option<Instant> {
        if self.tool_state.told {
            return None;
        }
        let (_, _, since) = self.tool_state.over?;
        let due = since.checked_add(RESTS)?;
        if Instant::now() < due {
            return Some(due);
        }
        self.tool_state.told = true;
        self.redraw();
        None
    }

    /// One end of a press of the first button. Whether it was on the tools.
    pub(crate) fn pressed_the_tools(&mut self, at: (f32, f32), element: ElementState) -> bool {
        let landed = self.tool_at(at);
        if element != ElementState::Pressed {
            return landed.is_some();
        }
        // A press anywhere takes the keyboard from the tools, and what was typed is given up.
        if self.tool_state.has_the_keyboard() {
            self.leave_the_tools();
        }
        let Some((strip, part)) = landed else {
            return false;
        };
        if let Some(part) = part {
            self.press_a_part(strip, part, false);
        }
        true
    }

    /// The keyboard goes back to the page.
    fn leave_the_tools(&mut self) {
        self.tool_state.typed = None;
        self.tool_state.chosen = None;
        self.redraw();
    }

    /// Does what `part` is for, pressed with the pointer or `by_key`.
    pub(crate) fn press_a_part(&mut self, strip: Strip, part: ToolPart, by_key: bool) {
        let before = self
            .tool_state
            .pressed
            .replace((part, Instant::now()))
            .filter(|(before, when)| *before == part && when.elapsed() < DOUBLE);
        self.tool_state.told = false;
        match part {
            ToolPart::At(place @ (Place::Page | Place::Size)) => self.type_into(place),
            ToolPart::At(Place::Command(index)) => {
                let Some(entry) = ENTRIES.get(index) else {
                    return;
                };
                if let Some(why) = self.command_dimmed(entry) {
                    // Its reason stands beneath it at once.
                    self.tool_state.told = true;
                    tell!("note: {why}");
                    self.redraw();
                    return;
                }
                if entry.label == Tool::TextBox.label() && before.is_some() && !by_key {
                    // The first press took the tool up or put it down; the second keeps it.
                    self.drawing = Some(self.drawing.unwrap_or(Drawing::Armed));
                    self.tool_state.kept = true;
                    self.mind_the_tools();
                    return;
                }
                self.do_the_command(entry);
            }
            ToolPart::At(Place::Hand) => self.put_the_tool_down(),
            ToolPart::At(Place::Menu(menu)) => {
                self.open_a_list(strip, part, menu.label, inside(menu), None, by_key);
            }
            ToolPart::At(Place::Task) => {
                let line = |task: &viewer_host::menu::Task| ContextLine {
                    name: task.title().into(),
                    key: None,
                    dimmed: None,
                    does: ContextLineDoes::Task(*task),
                };
                let now = self.tools_look().task;
                let on = TASKS.iter().position(|task| *task == now);
                let lines = TASKS.iter().map(line).collect();
                self.open_a_list(strip, part, "Task", vec![lines], on, by_key);
            }
            ToolPart::Sizes => {
                let line = |(at, (name, _)): (usize, &(&'static str, _))| ContextLine {
                    name: (*name).into(),
                    key: None,
                    dimmed: None,
                    does: ContextLineDoes::Size(at),
                };
                let on = self.tools_look().size.chosen;
                let lines = SIZES.iter().enumerate().map(line).collect();
                self.open_a_list(strip, part, "Size", vec![lines], on, by_key);
            }
            // This window has no menus: the list of every command is them (ADR 10761).
            ToolPart::More if strip == Strip::Row => self.find_a_command(),
            ToolPart::More => {
                let groups = self.behind_the_bar();
                self.open_a_list(strip, part, "More", groups, None, by_key);
            }
            ToolPart::At(
                Place::Line | Place::Space | Place::File | Place::Tabs | Place::Search,
            ) => {}
        }
    }

    /// What stands under the bar's *more*: what had no room, and what the task has behind it.
    fn behind_the_bar(&self) -> Vec<Vec<ContextLine>> {
        let look = self.tools_look();
        let hidden = self
            .strip_place(Strip::Bar)
            .zip(self.chrome.as_ref())
            .map_or_else(Vec::new, |(place, chrome)| {
                self.strip_of(Strip::Bar, &look).hidden(chrome, place)
            });
        let behind = bar(SYSTEM, look.task).behind;
        let mut groups = vec![Vec::new()];
        for place in hidden.into_iter().chain([Place::Line]).chain(behind) {
            let line = match place {
                Place::Command(index) => line_of(index),
                Place::Menu(menu) => ContextLine {
                    name: menu.label.into(),
                    key: None,
                    dimmed: None,
                    does: ContextLineDoes::Open(menu),
                },
                _ => {
                    groups.push(Vec::new());
                    continue;
                }
            };
            if let Some(group) = groups.last_mut() {
                group.push(line);
            }
        }
        groups.retain(|group| !group.is_empty());
        groups
    }

    /// Opens a list beneath `part`, with the keyboard on the line at `on` where one is chosen now.
    fn open_a_list(
        &mut self,
        strip: Strip,
        part: ToolPart,
        name: &'static str,
        groups: Vec<Vec<ContextLine>>,
        on: Option<usize>,
        by_key: bool,
    ) {
        let look = self.tools_look();
        let under = self
            .strip_place(strip)
            .zip(self.chrome.as_ref())
            .and_then(|(place, chrome)| self.strip_of(strip, &look).place_of(part, chrome, place))
            .map_or((0.0, 0.0), |(x, y, _, tall)| (x, y + tall));
        self.put_up_a_list(name, groups, under, on.or(by_key.then_some(0)));
    }

    /// Puts up a list at `at`, its commands faint where they can do nothing now.
    fn put_up_a_list(
        &mut self,
        name: &'static str,
        mut groups: Vec<Vec<ContextLine>>,
        at: (f32, f32),
        on: Option<usize>,
    ) {
        for line in groups.iter_mut().flatten() {
            if let ContextLineDoes::Command(index) = line.does {
                line.dimmed = ENTRIES
                    .get(index)
                    .and_then(|entry| self.command_dimmed(entry));
            }
        }
        if groups.is_empty() {
            return;
        }
        self.leave_the_tools();
        self.context_menu = Some(OpenMenu {
            card: ContextCard::new(name, groups, at, false).on(on),
            thing: None,
        });
        self.redraw();
    }

    /// The menu `menu` in the place of the list it was chosen from, which was at `at`.
    pub(crate) fn open_the_menu_inside(&mut self, menu: &'static Submenu, at: (f32, f32)) {
        self.put_up_a_list(menu.label, inside(menu), at, Some(0));
    }

    /// This task is chosen: its bar comes, and nothing else changes.
    pub(crate) fn choose_the_task(&mut self, task: viewer_host::menu::Task) {
        self.tool_state.tools.task = task;
        self.redraw();
    }

    /// The size at `at` of the list is chosen.
    pub(crate) fn choose_the_size(&mut self, at: usize) {
        if let Some((_, zoom)) = SIZES.get(at) {
            self.dispatch(Command::Zoom {
                zoom: *zoom,
                at: None,
            });
        }
    }

    // ---------------------------------------------------------------------------------------------
    // The keyboard.
    // ---------------------------------------------------------------------------------------------

    /// The keyboard goes into the field at `place`, with what stands there ready to be replaced.
    fn type_into(&mut self, place: Place) {
        let look = self.tools_look();
        let words = if place == Place::Page {
            look.page.shown
        } else {
            look.size.shown
        };
        self.tool_state.chosen = Some((Strip::Row, ToolPart::At(place)));
        self.tool_state.typed = Some(TypedField {
            place,
            words,
            fresh: true,
            refused: None,
        });
        self.redraw();
    }

    /// The keyboard goes into the page's field; a row that was hidden comes back with it, since a number
    /// typed where nobody sees it is no way to a page.
    pub(crate) fn type_a_page(&mut self) {
        if std::mem::take(&mut self.tool_state.tools.hidden) {
            self.settle_the_room(false);
        }
        if self
            .stops_of(Strip::Row)
            .contains(&ToolPart::At(Place::Page))
        {
            self.type_into(Place::Page);
        } else {
            tell!("note: {}", viewer_host::tools::NO_PAGE_FIELD);
        }
    }

    /// A key as the tools have it while the keyboard is on them, or F6, which brings it there. Whether
    /// it was one of them.
    ///
    /// F6 goes round: the page, the row, the bar, the line above the page, the strip beside it, and the
    /// page again.
    pub(crate) fn tools_key(&mut self, key: &Key<&str>) -> bool {
        let f6 = *key == Key::Named(NamedKey::F6);
        let Some((strip, part)) = self.tool_state.chosen else {
            let first = self.stops_of(Strip::Row).first().copied();
            if !f6 || self.line.has_the_keyboard() || first.is_none() {
                return false;
            }
            self.tool_state.chosen = first.map(|part| (Strip::Row, part));
            self.redraw();
            return true;
        };
        if self.tool_state.typed.is_some() && self.key_in_the_field(key) {
            self.redraw();
            return true;
        }
        let stops = self.stops_of(strip);
        let at = stops.iter().position(|stop| *stop == part).unwrap_or(0);
        let last = stops.len().saturating_sub(1);
        let before = at.checked_sub(1).unwrap_or(last);
        let after = if at >= last { 0 } else { at.saturating_add(1) };
        let to = match key {
            Key::Named(NamedKey::Tab) if self.shift => before,
            Key::Named(NamedKey::Tab | NamedKey::ArrowRight) => after,
            Key::Named(NamedKey::ArrowLeft) => before,
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => last,
            Key::Named(NamedKey::Enter | NamedKey::Space | NamedKey::ArrowDown) => {
                // The keyboard is the page's again once a button did its work.
                self.leave_the_tools();
                self.press_a_part(strip, part, true);
                return true;
            }
            Key::Named(NamedKey::F6) => {
                self.leave_the_tools();
                let bar = self.stops_of(Strip::Bar).first().copied();
                if strip == Strip::Row && bar.is_some() {
                    self.tool_state.chosen = bar.map(|part| (Strip::Bar, part));
                    return true;
                }
                // The line takes the key where one stands, else the strip beside the page, and else the page has
                // the keyboard.
                if !self.line_key(key) {
                    self.enter_the_signatures();
                }
                return true;
            }
            Key::Named(NamedKey::Escape) => {
                self.leave_the_tools();
                return true;
            }
            // Any other key is the page's, and the keyboard goes there with it.
            _ => {
                self.leave_the_tools();
                return false;
            }
        };
        self.tool_state.typed = None;
        self.tool_state.chosen = stops.get(to).map(|part| (strip, *part));
        self.redraw();
        true
    }

    /// What the keyboard goes through in `strip`.
    fn stops_of(&self, strip: Strip) -> Vec<ToolPart> {
        let look = self.tools_look();
        self.strip_place(strip)
            .zip(self.chrome.as_ref())
            .map_or_else(Vec::new, |(place, chrome)| {
                self.strip_of(strip, &look).stops(chrome, place)
            })
    }

    /// A key typed into the field that has the keyboard. Whether it was the field's.
    fn key_in_the_field(&mut self, key: &Key<&str>) -> bool {
        let chord = self.control || self.alt;
        let Some(typed) = self.tool_state.typed.as_mut() else {
            return false;
        };
        match key {
            Key::Character(text) if chord => {
                if self.control && text.eq_ignore_ascii_case("a") {
                    typed.fresh = true;
                    return true;
                }
                return false;
            }
            Key::Character(_) | Key::Named(NamedKey::Space) => {
                if std::mem::take(&mut typed.fresh) {
                    typed.words.clear();
                }
                typed.refused = None;
                typed.words.push_str(match key {
                    Key::Character(text) => text,
                    _ => " ",
                });
            }
            Key::Named(NamedKey::Backspace | NamedKey::Delete) => {
                typed.refused = None;
                if std::mem::take(&mut typed.fresh) {
                    typed.words.clear();
                } else {
                    typed.words.pop();
                }
            }
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::End) => {
                typed.fresh = false;
            }
            Key::Named(NamedKey::Enter) => {
                let (place, words) = (typed.place, typed.words.clone());
                let means = if place == Place::Page {
                    page_typed(&self.viewer, &words)
                } else {
                    size_typed(&words)
                };
                match means {
                    Ok(command) => {
                        self.leave_the_tools();
                        self.dispatch(command);
                    }
                    Err(said) => {
                        tell!("note: {said}");
                        if let Some(typed) = self.tool_state.typed.as_mut() {
                            typed.refused = Some(said);
                            typed.fresh = true;
                        }
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// The tools as they are read out while the keyboard is on them.
    pub(crate) fn tools_aloud(&self) -> Option<Asked> {
        let (strip, _) = self.tool_state.chosen?;
        let look = self.tools_look();
        Some(
            self.strip_of(strip, &look)
                .aloud(self.chrome.as_ref()?, self.strip_place(strip)?),
        )
    }
}

/// The line of the command at `index`.
fn line_of(index: usize) -> ContextLine {
    ContextLine {
        name: ENTRIES[index].label.into(),
        key: ENTRIES[index].chord(SYSTEM).map(chord_words),
        dimmed: None,
        does: ContextLineDoes::Command(index),
    }
}

/// The commands inside `menu`, one group.
fn inside(menu: &'static Submenu) -> Vec<Vec<ContextLine>> {
    let lines: Vec<ContextLine> = ENTRIES
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.within == Some(menu) && has(entry))
        .map(|(index, _)| line_of(index))
        .collect();
    if lines.is_empty() {
        Vec::new()
    } else {
        vec![lines]
    }
}
