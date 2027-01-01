//! The box of a note and the bar at the marked words, in the window that draws its own controls (ADRs
//! 11354, 11355).
//!
//! What the box says and what its buttons come to are [`viewer_host::noting`]'s, what the bar offers and
//! where it stands [`viewer_host::marked_bar`]'s, and their shape is [`viewer_ui::chrome::NoteCard`]'s
//! and [`viewer_ui::chrome::MarkedButtons`]'. What is here is this window's half: the caret, which of the
//! box's stops has the keyboard, and which presses and keys are theirs.

use viewer_core::{Answer, Command, Holding, PopupWindow, Query, Selection};
use viewer_host::answering::Answering;
use viewer_host::marked_bar::{self, By, MarkedBar};
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::noting::{Came, NO_BOX, Noting, Shown, beside_the_marking};
use viewer_host::{Mode, Preferences, WindowAct, tell};
use viewer_ui::chrome::{MarkedButtons, NoteCard, NotePress, Over};
use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use crate::typing::{after, before, caret_boundary, note_typed};

/// What this window keeps of the box and of the bar.
#[derive(Debug, Default)]
pub(crate) struct AtTheNote {
    /// The step of the box the rest is about ([`Shown::stage`]).
    stage: Option<u64>,
    /// The caret in its field, a byte offset.
    caret: usize,
    /// Which of its stops has the keyboard.
    focus: usize,
    /// The first line of its reading part that is seen.
    from: usize,
    /// The commands of the bar that is up.
    commands: Vec<usize>,
    /// The bar's button under the pointer, or with the keyboard.
    chosen: Option<usize>,
    /// Whether the keyboard is in the bar.
    in_the_bar: bool,
}

/// Whether the bar may offer `entry` here.
fn has(entry: &Entry) -> bool {
    !matches!(entry.does, viewer_host::menu::Does::Tools(_))
}

/// `at` a whole number of buttons on from `now`, round and round.
fn stepped(now: Option<usize>, forward: bool, many: usize) -> Option<usize> {
    let last = many.checked_sub(1)?;
    Some(match (now, forward) {
        (None, true) => 0,
        (None, false) => last,
        (Some(now), true) if now >= last => 0,
        (Some(now), true) => now.saturating_add(1),
        (Some(now), false) => now.checked_sub(1).unwrap_or(last),
    })
}

impl App {
    /// The window the two are drawn over.
    pub(crate) fn over(&self) -> Option<Over> {
        let (width, height, scale) = self.window()?;
        let edge = self.corner();
        Some(Over {
            width,
            height,
            scale,
            edge,
            above: edge.1,
        })
    }

    /// What the box says now, or nothing while none is up. A tab that waits for a page's read has none.
    pub(crate) fn note_shown(&self) -> Option<Shown> {
        if !self.noting.is_open() || self.waits_for_its_document() {
            return None;
        }
        self.noting.shown(&self.viewer, &self.preferences)
    }

    /// `shown` as this window has it.
    fn note_card<'a>(&self, shown: &'a Shown) -> NoteCard<'a> {
        let text = shown.field.as_ref().map_or("", |field| field.text.as_str());
        NoteCard {
            shown,
            caret: caret_boundary(text, self.at_the_note.caret),
            focus: self.at_the_note.focus,
            from: self.at_the_note.from,
        }
    }

    /// The box, drawn.
    pub(crate) fn note_list(&self) -> Option<pdf_render::DisplayList> {
        let shown = self.note_shown()?;
        Some(
            self.note_card(&shown)
                .draw(self.chrome.as_ref()?, self.over()?),
        )
    }

    /// The bar as it stands.
    fn marked_buttons(&self) -> Option<MarkedButtons<'_>> {
        let (x, y) = self.marked_bar.place()?;
        let corner = self.corner();
        Some(MarkedButtons {
            commands: &self.at_the_note.commands,
            at: (x + corner.0, y + corner.1),
            chosen: self.at_the_note.chosen,
        })
    }

    /// The bar, drawn.
    pub(crate) fn marked_bar_list(&self) -> Option<pdf_render::DisplayList> {
        Some(
            self.marked_buttons()?
                .draw(self.chrome.as_ref()?, self.over()?),
        )
    }

    /// The box or the bar as a screen reader is told it: the box while it is up, the bar while the
    /// keyboard is in it.
    pub(crate) fn note_aloud(&self) -> Option<viewer_accessibility::Asked> {
        if self.at_the_note.in_the_bar {
            return self.marked_buttons().map(|bar| bar.aloud());
        }
        let shown = self.note_shown()?;
        Some(self.note_card(&shown).aloud())
    }

    /// The popups to be drawn beside the box: all but the one it stands for.
    pub(crate) fn popups_beside(&self, windows: Vec<PopupWindow>) -> Vec<PopupWindow> {
        self.noting.others(windows)
    }

    /// Before a frame, a key or a press: the box follows its comment, comes where a click opened one, and
    /// its caret begins anew at each of its steps.
    pub(crate) fn mind_the_note(&mut self) {
        if !self.noting.looks_for_popups() || self.waits_for_its_document() {
            return;
        }
        let popups = viewer_host::popup::open(&self.viewer);
        if self.noting.follow(&self.viewer, &popups) {
            self.redraw();
        }
        let Some(shown) = self.note_shown() else {
            self.at_the_note.stage = None;
            return;
        };
        if self.at_the_note.stage != Some(shown.stage) {
            self.at_the_note.stage = Some(shown.stage);
            self.at_the_note.from = 0;
            self.at_the_note.focus = 0;
            self.at_the_note.caret = shown.field.map_or(0, |field| field.text.len());
            self.typing = None;
            self.redraw();
        }
    }

    /// Something done at the box, and what came of it sent and said. A name given there is the setting's,
    /// and kept as one changed on the card of settings is.
    fn at_the_box(
        &mut self,
        done: impl FnOnce(&mut Noting, &dyn Answering, &mut Preferences) -> Came,
    ) {
        let before = self.preferences.author_text();
        let came = done(&mut self.noting, &self.viewer, &mut self.preferences);
        for command in came.send {
            self.dispatch(command);
        }
        let name = self.preferences.author_text();
        if name != before {
            self.reader.annotation_author = Some(name.clone());
            self.keep_setting(viewer_host::kept_settings::Value::Author(Some(name)));
        }
        if let Some(said) = came.said {
            tell!("note: {said}");
        }
        if let Some(place) = came.show_signed {
            self.show_as_signed(place);
        }
        self.mind_the_note();
        self.redraw();
    }

    /// The first button was pressed on the page at `at`, beside the box: what stands in it is kept, and
    /// the box and the bar go.
    pub(crate) fn pressed_beside_the_note(&mut self, at: (f32, f32)) {
        self.put_the_bar_away();
        if self.noting.is_open() {
            self.at_the_box(|noting, viewer, preferences| {
                noting.pressed_beside(viewer, preferences, Some(at))
            });
        }
    }

    /// A press on an open popup: its comment's box is put up in its place. Whether it was on one.
    pub(crate) fn press_on_note(&mut self, at: (f32, f32)) -> bool {
        // The last one drawn is the one on top.
        let windows = viewer_host::popup::open(&self.viewer);
        let Some(comment) = windows
            .iter()
            .rev()
            .find(|window| viewer_host::covers(window.quad, at))
            // not a repair: a popup that belongs to no comment is one of its own.
            .map(|window| window.parent.unwrap_or(window.annotation))
        else {
            return false;
        };
        self.at_the_box(|noting, viewer, _| noting.open_on(viewer, comment));
        true
    }

    /// The first button is let go on the page at `at`, before the document is told: where that opens a
    /// comment, its box is what comes, and where it is on a signature or on what only looks like one, its
    /// card. Returns where the document is to be told so ([`viewer_host::signature_strip::clicked`]).
    pub(crate) fn clicked_for_a_note(&mut self, at: (f32, f32)) -> (f32, f32) {
        if !self.waits_for_its_document() {
            let told = viewer_host::signature_strip::clicked(
                &self.signatures.strip,
                &mut self.noting,
                &self.viewer,
                at,
            );
            if self.noting.told().is_some() {
                self.trace_the_card();
                return told;
            }
        }
        let comment = match self.viewer.query(Query::Annotation(Holding::At(at))) {
            Answer::Annotation { annotation, .. } => Some(annotation),
            _ => None,
        };
        let open = viewer_host::popup::open(&self.viewer);
        self.noting.clicked(comment, &open);
        at
    }

    /// Words were marked, or a press let go of them: the bar comes beside them where there is a place
    /// for it.
    pub(crate) fn words_were_marked(&mut self, by: By) {
        self.put_the_bar_away();
        let Some((width, height, scale)) = self.window() else {
            return;
        };
        if self.noting.is_open() || !matches!(Mode::of(&self.presenting), Mode::Reading) {
            return;
        }
        let commands = marked_bar::offered(&self.viewer, &has);
        if commands.is_empty() {
            return;
        }
        let corner = self.corner();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let room = (
            0.0,
            0.0,
            self.page_width(width) as f32,
            (height as f32 - corner.1).max(0.0),
        );
        let size = MarkedButtons::size(commands.len(), scale);
        let up = self
            .marked_bar
            .after_marking(&self.viewer, by, size, room, scale);
        if let Some((x, y)) = up {
            self.at_the_note.commands = commands;
            self.trace.say(
                crate::trace::Topic::Events,
                format_args!("the bar at the marked words is up at {x:.0} {y:.0}"),
            );
            self.redraw();
        }
    }

    /// The bar goes. Whether it was up.
    pub(crate) fn put_the_bar_away(&mut self) -> bool {
        self.at_the_note.in_the_bar = false;
        self.at_the_note.chosen = None;
        let was = self.marked_bar.put_away();
        if was {
            self.redraw();
        }
        was
    }

    /// Whether something else of the window has the keyboard or lies over the page.
    fn others_have_the_keys(&self) -> bool {
        self.card_up().is_some()
            || self.context_menu.is_some()
            || self.commands.search.shown
            || self.menu.shown
            || self.about.shown
            || self.find.shown
            || self.typed_line_is_up()
            || self.line.has_the_keyboard()
            || self.tool_state.has_the_keyboard()
            || self.panel.has_the_keyboard()
    }

    /// Whether every key is the box's or the bar's, letters too.
    pub(crate) fn note_takes_the_keys(&self) -> bool {
        self.at_the_note.in_the_bar || self.noting.is_writing()
    }

    /// A key as the box or the bar has it. Whether it was theirs.
    pub(crate) fn note_key(&mut self, key: &Key<&str>) -> bool {
        self.mind_the_note();
        if self.others_have_the_keys() {
            return false;
        }
        if self.bar_key(key) {
            return true;
        }
        let Some(shown) = self.note_shown() else {
            return false;
        };
        let card = self.note_card(&shown);
        let drawn = self.chrome.as_ref().zip(self.over());
        let stops = card.stops();
        match key {
            Key::Named(NamedKey::Escape) => {
                self.at_the_box(|noting, _, _| noting.leave());
                return true;
            }
            Key::Named(NamedKey::Tab) => {
                let now = (self.at_the_note.focus < stops).then_some(self.at_the_note.focus);
                self.at_the_note.focus = stepped(now, !self.shift, stops).unwrap_or(0);
                self.redraw();
                return true;
            }
            _ => {}
        }
        if let (true, Some(field)) = (card.in_the_field(), &shown.field) {
            let line = |down| drawn.and_then(|(chrome, on)| card.line(down, chrome, on));
            let (above, below) = match key {
                Key::Named(NamedKey::ArrowUp) => (line(false), None),
                Key::Named(NamedKey::ArrowDown) => (None, line(true)),
                _ => (None, None),
            };
            let caret = card.caret;
            let (text, one_line) = (field.text.clone(), field.one_line);
            self.typed_in_the_box(
                &text,
                one_line,
                above.or(below).unwrap_or(caret),
                caret,
                key,
            );
            return true;
        }
        let button = card.button();
        let scrolled = |by| drawn.map_or(card.from, |(chrome, on)| card.scrolled(by, chrome, on));
        match key {
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                if let Some(button) = button {
                    self.at_the_box(|noting, viewer, preferences| {
                        noting.press(viewer, preferences, button)
                    });
                }
            }
            Key::Named(NamedKey::ArrowUp) => self.at_the_note.from = scrolled(-1),
            Key::Named(NamedKey::ArrowDown) => self.at_the_note.from = scrolled(1),
            Key::Named(NamedKey::PageUp) => self.at_the_note.from = scrolled(-10),
            Key::Named(NamedKey::PageDown) => self.at_the_note.from = scrolled(10),
            // The page's other keys stay the page's while the box is only read.
            _ => return false,
        }
        self.redraw();
        true
    }

    /// A key while the box's field has the keyboard: `text` is what it holds, `caret` where the caret is
    /// and `line` where a line up or down puts it.
    fn typed_in_the_box(
        &mut self,
        text: &str,
        one_line: bool,
        line: usize,
        caret: usize,
        key: &Key<&str>,
    ) {
        let moved = match key {
            Key::Named(NamedKey::Enter) if self.control || one_line => {
                self.at_the_box(Noting::keep);
                return;
            }
            Key::Named(NamedKey::ArrowLeft) => before(text, caret),
            Key::Named(NamedKey::ArrowRight) => after(text, caret),
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) => line,
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => text.len(),
            Key::Character(letter) if self.control => {
                if letter.eq_ignore_ascii_case("v") {
                    let mut pasted = self.clipboard.clone();
                    if one_line {
                        pasted = pasted.replace(['\r', '\n'], " ");
                    }
                    self.put_in_the_box(text, caret, &Key::Character(&pasted));
                }
                return;
            }
            _ => {
                self.put_in_the_box(text, caret, key);
                return;
            }
        };
        self.at_the_note.caret = moved;
        self.redraw();
    }

    /// What `key` types at `caret` in the box's field.
    fn put_in_the_box(&mut self, text: &str, caret: usize, key: &Key<&str>) {
        if let Some((typed, moved)) = note_typed(text, caret, key) {
            if let Some(typed) = typed {
                self.noting.typed(typed);
            }
            self.at_the_note.caret = moved;
            self.redraw();
        }
    }

    /// A key while the bar is up. Whether it was the bar's: any key that is not takes the bar away and
    /// does what it always does.
    fn bar_key(&mut self, key: &Key<&str>) -> bool {
        if self.marked_bar.place().is_none() {
            return false;
        }
        let many = self.at_the_note.commands.len();
        let inside = self.at_the_note.in_the_bar;
        let forward = match key {
            Key::Named(NamedKey::Tab) => !self.shift,
            Key::Named(NamedKey::ArrowRight) if inside => true,
            Key::Named(NamedKey::ArrowLeft) if inside => false,
            Key::Named(NamedKey::Enter | NamedKey::Space) if inside => {
                if let Some(nth) = self.at_the_note.chosen {
                    self.do_in_the_bar(nth);
                }
                return true;
            }
            Key::Named(NamedKey::Escape) => return self.put_the_bar_away(),
            // Held to be pressed with a letter, and nothing by themselves.
            Key::Named(
                NamedKey::Control
                | NamedKey::Shift
                | NamedKey::Alt
                | NamedKey::AltGraph
                | NamedKey::Super,
            ) => return false,
            _ => {
                self.put_the_bar_away();
                return false;
            }
        };
        let now = self.at_the_note.chosen.filter(|_| inside);
        self.at_the_note.in_the_bar = true;
        self.at_the_note.chosen = stepped(now, forward, many);
        self.redraw();
        true
    }

    /// The bar's button at `nth` was pressed.
    fn do_in_the_bar(&mut self, nth: usize) {
        let entry = self
            .at_the_note
            .commands
            .get(nth)
            .and_then(|&entry| ENTRIES.get(entry));
        self.put_the_bar_away();
        if let Some(entry) = entry {
            self.do_the_command(entry);
        }
    }

    /// The first button was pressed at `at`, in device pixels of the window. Whether that was on the box
    /// or the bar.
    pub(crate) fn pressed_the_note(&mut self, at: (f32, f32)) -> bool {
        self.mind_the_note();
        if self.others_lie_over_the_note() {
            return false;
        }
        if let Some(bar) = self.marked_buttons()
            && let Some((_, _, scale)) = self.window()
            && let Some(nth) = bar.button_at(at, scale)
        {
            self.do_in_the_bar(nth);
            return true;
        }
        let Some(shown) = self.note_shown() else {
            return false;
        };
        let (Some(chrome), Some(on)) = (self.chrome.as_ref(), self.over()) else {
            return false;
        };
        match self.note_card(&shown).press(at, chrome, on) {
            NotePress::Beside => return false,
            NotePress::Nothing => {}
            NotePress::Field(caret) => {
                self.at_the_note.caret = caret;
                self.at_the_note.focus = 0;
            }
            NotePress::Button(button) => self.at_the_box(|noting, viewer, preferences| {
                noting.press(viewer, preferences, button)
            }),
        }
        self.panel.leave_the_keyboard();
        self.redraw();
        true
    }

    /// Whether something is drawn over the box and the bar.
    fn others_lie_over_the_note(&self) -> bool {
        self.card_up().is_some()
            || self.context_menu.is_some()
            || self.commands.search.shown
            || self.menu.shown
            || self.about.shown
    }

    /// The pointer moved. Whether the box or the bar is beneath it.
    pub(crate) fn pointed_at_the_note(&mut self, at: (f32, f32)) -> bool {
        let Some((_, _, scale)) = self.window() else {
            return false;
        };
        if let Some(bar) = self.marked_buttons() {
            let over = bar.button_at(at, scale);
            if !self.at_the_note.in_the_bar && over != self.at_the_note.chosen {
                self.at_the_note.chosen = over;
                self.redraw();
            }
            if over.is_some() {
                self.arrow_for_the_pointer();
                return true;
            }
            let corner = self.corner();
            if self
                .marked_bar
                .pointer_at((at.0 - corner.0, at.1 - corner.1), scale)
            {
                self.put_the_bar_away();
                self.redraw();
            }
        }
        let on_the_box = self.is_on_the_box(at);
        if on_the_box {
            self.arrow_for_the_pointer();
        }
        on_the_box
    }

    /// The plain arrow, over a thing of the window's own.
    pub(crate) fn arrow_for_the_pointer(&self) {
        if let Some(state) = self.state.as_ref() {
            state.window.set_cursor(winit::window::CursorIcon::Default);
        }
    }

    /// Whether `at` is on the box.
    fn is_on_the_box(&self, at: (f32, f32)) -> bool {
        let Some(shown) = self.note_shown() else {
            return false;
        };
        let (Some(chrome), Some(on)) = (self.chrome.as_ref(), self.over()) else {
            return false;
        };
        self.note_card(&shown).press(at, chrome, on) != NotePress::Beside
    }

    /// The wheel was turned at `at`, `by` down: a long comment scrolls in its box, and the page beneath
    /// stays. Whether the box had it. Anywhere else the page moves, and the bar goes.
    pub(crate) fn wheel_the_note(&mut self, at: (f32, f32), by: f32) -> bool {
        if !self.is_on_the_box(at) {
            self.put_the_bar_away();
            return false;
        }
        if let (Some(shown), Some(chrome), Some(on)) =
            (self.note_shown(), self.chrome.as_ref(), self.over())
        {
            let lines = if by > 0.0 { 3 } else { -3 };
            self.at_the_note.from = self.note_card(&shown).scrolled(lines, chrome, on);
            self.redraw();
        }
        true
    }

    /// *Note*: with words marked, a box beside them; otherwise the tool is taken up or put down.
    pub(crate) fn note_act(&mut self) {
        self.put_the_bar_away();
        if self.waits_for_its_document() {
            tell!("note: {}", viewer_host::in_order::NOT_THERE_ANY_MORE);
            return;
        }
        match beside_the_marking(&self.viewer) {
            Some(at) => self.at_the_box(|noting, viewer, _| noting.begin(viewer, at)),
            None => tell!("note: {}", self.arranging.toggle_note()),
        }
    }

    /// A note is to be written at `at` on the page, where the tool was pressed.
    pub(crate) fn note_at(&mut self, at: (f32, f32)) {
        self.at_the_box(|noting, viewer, _| noting.begin(viewer, at));
    }

    /// Enter while the *Note* tool is in the hand: a note in the middle of what is seen of the page.
    pub(crate) fn note_tool_by_key(&mut self) -> bool {
        if !self.arranging.places_a_note() || self.waits_for_its_document() {
            return false;
        }
        let Some((width, height, _)) = self.window() else {
            return false;
        };
        let viewport = (
            self.page_width(width),
            height.saturating_sub(self.room.row()),
        );
        // The viewer of this window answers as it is asked.
        let Ok(Some((from, to))) =
            viewer_host::annotating::box_in_the_middle(&self.viewer, viewport)
        else {
            return false;
        };
        let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
        self.arrange(middle, viewer_core::PointerAction::Pressed);
        true
    }

    /// *Reply*, *Done* and the decisions.
    pub(crate) fn note_named(&mut self, act: WindowAct) {
        if !self.noting.is_on_a_comment() {
            tell!("note: {NO_BOX}");
            return;
        }
        self.at_the_box(|noting, viewer, preferences| match act {
            WindowAct::InTheBox(button) => noting.press(viewer, preferences, button),
            WindowAct::Decide(state) => noting.set(preferences, state),
            _ => Came::default(),
        });
    }

    /// Enter on the comment the keyboard is on: its box is put up, and the keyboard goes into it.
    pub(crate) fn open_the_note(&mut self, comment: pdf_syntax::ObjectId) {
        self.at_the_box(|noting, viewer, _| noting.open_on(viewer, comment));
    }

    /// `act` chosen for `comment` in the menu under the pointer.
    pub(crate) fn note_from_a_menu(&mut self, comment: pdf_syntax::ObjectId, act: WindowAct) {
        self.at_the_box(|noting, viewer, _| noting.open_on(viewer, comment));
        self.note_named(act);
    }

    /// `deed` was asked of what is chosen in the list by a person without a name: the box of `comment`, the
    /// first of them, asks for it and then does the deed.
    pub(crate) fn name_for(&mut self, comment: pdf_syntax::ObjectId, deed: viewer_core::Edit) {
        self.at_the_box(|noting, viewer, _| noting.open_on(viewer, comment));
        self.at_the_box(|noting, viewer, _| {
            noting.follow(viewer, &viewer_host::popup::open(viewer));
            noting.ask_for_a_name(deed)
        });
    }

    /// Whether `command` marks everything, which brings the bar for the keyboard.
    pub(crate) fn marks_all(command: &Command) -> bool {
        matches!(command, Command::Select(Selection::All))
    }

    /// The document in front goes behind another: the bar goes, and the box begins anew for the other.
    pub(crate) fn no_note_in_sight(&mut self) {
        self.at_the_note = AtTheNote::default();
        self.marked_bar = MarkedBar::default();
    }
}
