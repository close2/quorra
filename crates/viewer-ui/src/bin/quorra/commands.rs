//! *Find a Command…* in this window, which has no menus: its list is them (ADRs 10761, 11166).
//!
//! What is found is [`viewer_host::command_search`]'s and the card is [`viewer_ui::chrome::CommandCard`].
//! What is here is this window's half: when the list has the keyboard and the pointer, what a command
//! needs that this window lacks, and carrying the chosen one out by the way its key would have gone.

use viewer_core::{Answer, Command, Query};
use viewer_host::command_search::Line;
use viewer_host::menu::{Does, Entry, Needs};
use viewer_host::{Mode, WindowAct, tell};
use viewer_ui::chrome::CommandPress;
use viewer_ui::winit_input::SYSTEM;
use winit::keyboard::Key;

use crate::app::App;

/// Why the other form of the tools is not here (ADR 11127 point 6).
const ONE_FORM: &str = "This window has its tools in one row only.";

/// Why no field needs fitting here.
const FIELDS_FIT: &str = "Every field of this window fits already.";

impl App {
    /// A key as the list has it, or the key that puts the list up. Whether it was one of them.
    ///
    /// Asked ahead of a field being typed into, which takes letters: this is a chord and writes none.
    pub(crate) fn commands_key(&mut self, key: &Key<&str>) -> bool {
        let held = self.held_now();
        let asked = viewer_ui::winit_input::stated(key).and_then(|stated| {
            let mode = Mode::of(&self.presenting);
            viewer_host::meaning(SYSTEM, stated, held, mode, self.waiting())
        });
        if let Some(viewer_host::Meaning::Window(WindowAct::FindCommand)) = asked {
            self.find_a_command();
            return true;
        }
        if !self.commands.search.shown {
            return false;
        }
        let lines = self.command_lines();
        let did = self.commands.key(key, !held.ctrl && !held.alt, &lines);
        self.command_pressed(did);
        true
    }

    /// Puts the list up, or takes it away.
    pub(crate) fn find_a_command(&mut self) {
        self.menu.hide();
        self.commands.search.toggle();
        self.redraw();
    }

    /// A press while the list is up.
    pub(crate) fn pressed_the_commands(&mut self, at: (f32, f32)) {
        let Some(window) = self.window() else {
            return;
        };
        let lines = self.command_lines();
        let did = self.commands.press(at, window, &lines);
        self.command_pressed(did);
    }

    /// The wheel while the list is up: `by` is how far it was turned down the list.
    pub(crate) fn wheel_the_commands(&mut self, by: f32) {
        let lines = self.command_lines().len();
        self.commands
            .search
            .step(if by > 0.0 { 1 } else { -1 }, lines);
        self.redraw();
    }

    /// What a key or a press did to the list.
    fn command_pressed(&mut self, did: CommandPress) {
        match did {
            CommandPress::Nothing => {}
            CommandPress::Changed => self.redraw(),
            CommandPress::Chose(entry) => {
                self.redraw();
                self.do_the_command(entry);
            }
        }
    }

    /// Carries `entry` out.
    pub(crate) fn do_the_command(&mut self, entry: &Entry) {
        if matches!(entry.does, Does::NullFontSubstitute) {
            self.null_font_substitute = !self.null_font_substitute;
            self.dispatch(Command::NullFontSubstitute(self.null_font_substitute));
            tell!(
                "note: {}",
                viewer_host::menu::null_font_note(self.null_font_substitute)
            );
            self.keep_setting(viewer_host::kept_settings::Value::FontSubstitute(
                self.null_font_substitute,
            ));
            return;
        }
        if let Does::SavesTo(to) = entry.does {
            self.save_goes(to);
            return;
        }
        if matches!(entry.does, Does::ToolBar) {
            self.show_or_hide_the_tools();
            return;
        }
        if matches!(entry.does, Does::Notices) {
            self.show_what_was_said(None);
            return;
        }
        if matches!(entry.does, Does::HiddenNotices) {
            if self.messages.bring_back(self.documents.focused()) {
                self.redraw();
            } else {
                tell!("note: {}", viewer_host::menu::NOTHING_HIDDEN);
            }
            return;
        }
        if let Does::StepComment { onward } = entry.does {
            self.comments.step(onward);
        }
        let mode = Mode::of(&self.presenting);
        self.do_what_was_decided(viewer_host::menu::decided(
            SYSTEM,
            &self.viewer,
            mode,
            entry,
        ));
    }

    /// The lines of the list now.
    pub(crate) fn command_lines(&self) -> Vec<Line> {
        let mut lines = self
            .commands
            .search
            .lines(SYSTEM, &|entry| self.command_dimmed(entry));
        self.steps().beneath(&mut lines);
        lines
    }

    /// What *Undo* and *Redo* would do to the document in front.
    pub(crate) fn steps(&self) -> viewer_host::past::Steps {
        viewer_host::past::Steps::of(&self.viewer, self.documents.focused())
            .for_pages(self.choice.for_how_many())
    }

    /// Why `entry` can do nothing in this window now.
    pub(crate) fn command_dimmed(&self, entry: &Entry) -> Option<&'static str> {
        match (entry.does, entry.acts(SYSTEM)) {
            (Does::Tools(_) | Does::FoldTools, _) => return Some(ONE_FORM),
            (_, Some(WindowAct::FitControls)) => return Some(FIELDS_FIT),
            _ => {}
        }
        entry.missing(match entry.needs {
            Needs::Nothing => true,
            Needs::MarkedWords => self.words_are_marked(),
            Needs::HeldThing => self.arranging.held().is_some(),
            Needs::OpenBox => self.noting.is_on_a_comment(),
            Needs::AnotherDocument => self.documents.len() > 1,
            Needs::LongDraw => self.still_drawing.is_some(),
            Needs::Conversion => self.converter.is_running(),
            Needs::ToUndo => self.steps().undo.is_some(),
            Needs::ToRedo => self.steps().redo.is_some(),
            Needs::AWord => self.the_word().is_some(),
            Needs::Marks => self.black_out.marks().mine > 0,
            Needs::AnyMark => self.black_out.marks().any(),
            Needs::EarlierStates => self.viewer.states_of(self.documents.focused()) > 1,
            Needs::ClosedTab => self.remembered.can_reopen(),
            Needs::ListOfFiles => self.remembered.has_a_list(),
            Needs::RememberedFiles => self.remembered.writes(self.look.remember),
            Needs::Password => self.kept.holds(self.documents.focused()),
            Needs::Changes => self.viewer.past_count(self.documents.focused()) > 0,
            // This window has no large tools, and said so above.
            Needs::LargeTools => false,
        })
    }

    /// Whether what `entry` switches is on.
    pub(crate) fn command_is_on(&self, entry: &Entry) -> bool {
        match entry.does {
            Does::Layout(layout) => self.layout == layout,
            Does::SavesTo(to) => self.look.save == to,
            Does::Remembered(viewer_host::remembered::Wants::Remember) => {
                self.remembered.writes(self.look.remember)
            }
            Does::SignatureLayer => self.signatures.strip.is_on(),
            Does::AsSigned => self.viewer.looks_as_signed(),
            Does::ToolBar => !self.tool_state.tools.hidden,
            Does::NullFontSubstitute => self.null_font_substitute,
            Does::BlackOut(viewer_host::blackout::Act::Fill(fill)) => self.arranging.fill() == fill,
            _ => false,
        }
    }

    /// Whether words are marked in the document in front.
    pub(crate) fn words_are_marked(&self) -> bool {
        matches!(
            self.viewer.query(Query::Selection),
            Answer::Selected(selected) if !selected.quads.is_empty()
        )
    }

    /// The list over the page, where it is up.
    pub(crate) fn commands_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        if !self.commands.search.shown {
            return None;
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.commands
            .draw(chrome, (width, height, scale), &self.command_lines())
    }
}
