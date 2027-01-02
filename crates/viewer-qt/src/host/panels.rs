//! The panels' rows: §12.3.3's outline, §12.3.4's miniatures, §8.11.4.3's `/Order`, §7.11.4's
//! files, §12.4.3's threads and §14.3.3's information, flattened because Qt's item model wants
//! them flat (ADR 0246; filed here by ADR 1908).

use viewer_core::{Answer, Command, Query};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::panel::{Icon, PanelRow, RowAction, Tab};
use viewer_host::past::Stands;
use viewer_host::step_pictures;
use viewer_host::trace::Topic;

use crate::bridge::ffi::{QtPage, QtRow, QtScatter};

use super::{DOCUMENT, Host};

/// One row of a tree as the C++ side sees it, beside what acting on it does.
///
/// The flattening is Qt's requirement rather than a convenience: `QAbstractItemModel` must answer
/// `rowCount` and `parent` for every node at any moment, so a lazily-built tree is not available
/// to it the way `GtkTreeListModel`'s is. ADR 0246.
#[derive(Debug, Clone)]
pub(super) struct Flat {
    /// What the row shows and how deep it is.
    pub(super) row: QtRow,
    /// What acting on it does, which stays on this side of the bridge.
    action: RowAction,
}

impl Host {
    /// A row of one of the three trees was activated.
    pub(crate) fn activate_row(&mut self, tree: u8, index: usize) {
        let Some(flat) = self.flat(tree, index) else {
            return;
        };
        let command = match flat.action.clone() {
            RowAction::Activate(object) => Command::Activate(object),
            RowAction::Extract { name } => Command::Extract { name },
            RowAction::ShowChange(at) => Command::ShowChange(at),
            RowAction::BackTo(at) => Command::BackTo(at),
            RowAction::TakeOut(at) => Command::TakeOut(at),
            RowAction::CopyChanges => {
                self.copy_the_changes();
                return;
            }
            // A switch is moved by `toggle_row` and a heading does nothing: §8.11.4.3's leading
            // text string is "a collection of related groups" under a heading, and the heading is
            // not a layer.
            // The tree opens the line to type in, whose answer is `say_row`'s.
            RowAction::Toggle { .. } | RowAction::Type { .. } | RowAction::Inert => return,
            RowAction::SaveKnown => {
                let said =
                    viewer_host::about::saved_beside(&self.state.viewer, &self.state.showing.path);
                self.say(&said);
                return;
            }
            said @ (RowAction::Say { .. } | RowAction::TakeOutKnown(_)) => {
                let Some(command) = viewer_host::about::command(&said) else {
                    return;
                };
                command
            }
        };
        if self.a_row_may_act() {
            self.dispatch(command);
        }
    }

    /// `words` typed into the line a row of *About* became: what the document says of itself from now
    /// on (ADR 11314).
    pub(crate) fn say_row(&mut self, tree: u8, index: usize, words: &str) {
        let Some(flat) = self.flat(tree, index) else {
            return;
        };
        if let RowAction::Type { key, .. } = flat.action.clone()
            && self.a_row_may_act()
        {
            self.dispatch(viewer_host::about::say(&key, Some(words)));
        }
    }

    /// Whether Enter on row `index` of panel `tree` shows another place, and so gives the keyboard to
    /// the page (ADR 10758 point 5).
    pub(crate) fn row_goes_there(&self, tree: u8, index: usize) -> bool {
        self.flat(tree, index)
            .is_some_and(|flat| flat.action.goes_there())
    }

    /// §8.11.4.3's switch on a row was moved.
    pub(crate) fn toggle_row(&mut self, tree: u8, index: usize, on: bool) {
        let Some(flat) = self.flat(tree, index) else {
            return;
        };
        if let RowAction::Toggle { group, locked, .. } = flat.action {
            // Table 99: "[t]he state of a locked group cannot be changed through the user
            // interface of an interactive PDF processor." The model refuses the click as well —
            // this is the second half of the same clause, said where the command is sent.
            if locked {
                self.say("that group is locked (Table 99) and its state cannot be changed");
                return;
            }
            self.switch_the_layer(group, on);
        }
    }

    /// One panel's rows, depth first.
    ///
    /// **And the machine is asked for a face for any character of them the compiled-in face
    /// lacks**, as the strip's labels are (ADR 1418): Qt falls back by family in a tree view exactly
    /// as it does in a tab bar, and drew a Chinese outline title as boxes on a machine whose
    /// covering face shares its family name with Latin ones.
    pub(crate) fn rows(&self, tree: u8) -> Vec<QtRow> {
        let rows: Vec<QtRow> = self
            .tree(tree)
            .map_or_default(|rows| rows.iter().map(|flat| flat.row.clone()).collect());
        for row in &rows {
            self.ask_machine(&row.label);
            self.ask_machine(&row.detail);
        }
        rows
    }

    /// What one of [`viewer_host::Tab`]'s panels is called.
    ///
    /// Asked rather than written into the C++ so that the seven words are one set of seven words: the
    /// same argument `notices` and `password_prompt` are here for.
    #[expect(
        clippy::unused_self,
        reason = "the bridge's Rust side is a set of methods on Host, so a constant answer is \
                  still a method — an associated function would need a second declaration"
    )]
    pub(crate) fn panel_label(&self, tab: u8) -> String {
        Tab::at(usize::from(tab)).map_or_else(String::new, |tab| tab.label().to_owned())
    }

    /// Why panel `tab` has nothing in it, or nothing where it has something: its name is then dimmed and
    /// its tip says this (ADR 11250).
    pub(crate) fn panel_empty(&self, tab: u8) -> String {
        let Some(tab) = Tab::at(usize::from(tab)) else {
            return String::new();
        };
        if tab == Tab::Finds {
            return self.why_no_finds();
        }
        let why = if tab == Tab::Pages {
            tab.nothing().filter(|_| self.page_count() == 0)
        } else {
            self.panels_empty.get(tab.index()).copied().flatten()
        };
        why.unwrap_or_default().to_owned()
    }

    /// Which of the panels is §12.3.4's, which is the one that is a list of pictures.
    ///
    /// Asked rather than written into the C++ so that the *order* of the panels is stated once:
    /// a panel inserted before this one in `viewer_host::Tab::ALL` moves this number, and a window
    /// that had the position written down would put a `QListView` where a `QTreeView` belongs.
    #[expect(
        clippy::unused_self,
        reason = "the bridge's Rust side is a set of methods on Host, so a constant answer is \
                  still a method — an associated function would need a second declaration"
    )]
    pub(crate) fn pages_panel(&self) -> u8 {
        pages_panel_index()
    }

    /// Which of the panels is §12.3.5's, whose presentation Table 153 and §12.3.6 decide.
    ///
    /// Asked across the bridge for `pages_panel`'s reason: the list of panels is
    /// `viewer_host::Tab` and a second one in C++ would be a second thing to keep level.
    #[expect(
        clippy::unused_self,
        reason = "the bridge's Rust side is a set of methods on Host, so a constant answer is \
                  still a method"
    )]
    pub(crate) fn files_panel(&self) -> u8 {
        u8::try_from(Tab::Files.index()).unwrap_or(u8::MAX)
    }

    /// How many rows §12.3.4's panel has, which is how many pages the document has.
    pub(crate) fn page_count(&self) -> usize {
        match self.state.viewer.query(Query::PageCount) {
            Answer::Count(count) => count,
            _ => 0,
        }
    }

    /// One row of §12.3.4's panel: the page's label, and its miniature where it states one.
    ///
    /// **Asked for one page at a time, when the model is about to draw that row**, which is the
    /// whole of `CLAUDE.md` section 2's rule reaching this panel — a call per page at build time would
    /// have moved the eager decode out of the launch path rather than out of the program.
    ///
    /// The picture is copied out rather than borrowed, unlike a frame's: a miniature is tens of
    /// kilobytes against a frame's megabytes, it is asked for once per row rather than once per
    /// present, and the C++ side keeps a `QPixmap` of it afterwards — so a borrow would buy one
    /// avoided copy at the price of a second cache on this side of the bridge.
    pub(crate) fn page_row(&self, index: usize) -> QtPage {
        let entry = viewer_host::page_entry(&self.state.viewer, index);
        self.ask_machine(&entry.label);
        // This program's own picture of the page as it is now, where there is one already.
        let drawn = self.state.page_pictures.picture(index);
        let drawn = drawn.map(step_pictures::Small::image);
        qt_page(entry.label, drawn.as_ref().or(entry.thumbnail.as_ref()))
    }

    /// How many of §12.3.4's miniatures the panel may keep, from the one place that decides it.
    ///
    /// The `QPixmap` cache is C++'s, because a `QPixmap` is, and the *bound* is
    /// [`viewer_host::KEPT_MINIATURES`] — asked for across the bridge rather than written down a
    /// second time, which is the same reason the panel labels are asked for.
    #[expect(
        clippy::unused_self,
        reason = "the bridge's Rust side is a set of methods on Host, so a constant answer is \
                  still a method — an associated function would need a second declaration"
    )]
    pub(crate) fn kept_miniatures(&self) -> usize {
        viewer_host::KEPT_MINIATURES
    }

    /// §12.3.6's preview picture for one attachment, asked for when a row is about to be drawn.
    ///
    /// [`Self::page_row`]'s shape and every one of its reasons: one file at a time, the pixels
    /// copied out because the C++ side keeps a `QPixmap` of them, and a zero width for a file
    /// that states no §12.3.4 `/Thumb` on its first page — which is most files, and is a document
    /// being quiet rather than a failure (ADR 1251). What the viewer has not said yet is
    /// [`QtPage::waiting`], which the C++ side does not keep.
    pub(crate) fn attachment_preview(&self, name: &str) -> QtPage {
        let preview = viewer_host::panel::attachment_preview(&self.state.viewer, name);
        QtPage {
            waiting: preview.is_err(),
            ..qt_page(String::new(), preview.unwrap_or(None).as_ref())
        }
    }

    /// Which panel holds *What I Changed*.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn changes_panel(&self) -> u8 {
        u8::try_from(Tab::Document.index()).unwrap_or(u8::MAX)
    }

    /// The line of *What I Changed* a row of the panel is, where it has a place.
    fn step_of(&self, index: usize) -> Option<viewer_core::Moment> {
        match self.flat(self.changes_panel(), index)?.action {
            RowAction::ShowChange(at) => Some(at),
            _ => None,
        }
    }

    /// The pictures beside `rows` brought up to the list; whether another one is there (ADR 11535).
    pub(crate) fn steps_look(&mut self, rows: &[u32], scale: f32) -> bool {
        let in_sight = rows
            .iter()
            .filter_map(|row| self.step_of(usize::try_from(*row).ok()?))
            .collect();
        step_pictures::attend_in(self, in_sight, scale)
    }

    /// Whether they are to be looked at again after a while.
    pub(crate) fn steps_want_a_look(&self) -> bool {
        self.state.showing.steps.wants_a_look()
    }

    /// The panel is no longer seen.
    pub(crate) fn steps_leave(&mut self) {
        self.state.showing.steps.leave();
    }

    /// The picture beside the row `index` of the panel, where there is one by now.
    pub(crate) fn step_picture(&self, index: usize) -> QtPage {
        let picture = self
            .step_of(index)
            .and_then(|at| self.state.showing.steps.picture(at))
            .map(step_pictures::Small::image);
        qt_page(String::new(), picture.as_ref())
    }

    /// How large it is drawn.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) const fn step_extent(&self) -> [u32; 2] {
        [step_pictures::WIDE, step_pictures::HIGH]
    }

    /// Where §12.3.6's `FreeForm` puts one file's thumbnail, from the one place all three windows
    /// ask.
    #[expect(
        clippy::unused_self,
        reason = "the bridge's Rust side is a set of methods on Host, so an answer that depends                   only on its argument is still a method"
    )]
    pub(crate) fn scatter_place(&self, name: &str) -> QtScatter {
        let (across, down) = viewer_host::panel::scattered(name);
        QtScatter { across, down }
    }

    /// Whether the files panel is drawing §12.3.6's `FreeForm` scatter rather than a list of rows.
    pub(crate) fn collection_scatters(&self) -> bool {
        match self.state.viewer.query(Query::Collection) {
            Answer::Collection { collection, .. } => {
                viewer_host::panel::presentation(&collection) == viewer_host::panel::Mode::FreeForm
            }
            _ => false,
        }
    }

    /// Table 158's `/Direction` `N`: whether the whole window region is the file navigation view's.
    pub(crate) fn collection_takes_the_window(&self) -> bool {
        match self.state.viewer.query(Query::Collection) {
            Answer::Collection { collection, .. } => viewer_host::panel::whole_window(&collection),
            _ => false,
        }
    }

    /// The rows of one panel, or none at all for the one panel that has no rows.
    ///
    /// **The match is exhaustive over [`viewer_host::Tab`] on purpose**, and it is this host's half
    /// of `doc/todo/30`'s "all three hosts stay level": a panel added to `viewer_host::Tab` fails
    /// to compile here, in `viewer-gtk` and in `viewer-ui` until each supplies a widget for it. It
    /// is `viewer_host::Key`'s mechanism applied to the other thing a window shows (ADR 0526).
    pub(super) fn panel_of(&mut self, tab: Tab) -> Vec<PanelRow> {
        use viewer_host::panel::{collection_rows, external_rows, file_rows, property_rows};
        match tab {
            // Not while the launch document's outline is being read off this thread: asking here
            // would read it on Qt's, in front of page one. Its arrival builds this panel again.
            Tab::Contents
                if self
                    .state
                    .preparing
                    .as_ref()
                    .is_some_and(viewer_host::Preparing::reads_the_outline)
                    && self.state.documents.focused() == DOCUMENT =>
            {
                vec![PanelRow::saying(viewer_host::panel::READING_THE_OUTLINE)]
            }
            // §12.3.4 is a page count and a picture per row rather than a tree; the C++ side asks
            // `page_count` and `page_row` for it, one row at a time.
            // `cpp/comments.cpp` and `cpp/finds.cpp` ask for a row as they draw it.
            Tab::Pages | Tab::Comments | Tab::Finds => Vec::new(),
            Tab::Contents | Tab::Layers | Tab::Articles => {
                viewer_host::panel::rows(tab, &self.state.viewer).unwrap_or_default()
            }
            // §12.3.5: "[i]f this dictionary is present in a PDF document, the interactive PDF
            // processor shall present the document as a portable collection." The collection is
            // asked for first because it decides how this same list is shown — §12.3.5.2's folder
            // tree and Table 155's columns where a document states one, the `/EmbeddedFiles`
            // tree's own order where it does not. Both mappings are `viewer_host::panel`'s, so
            // this window and `viewer-gtk` present a collection identically.
            Tab::Files => {
                let files = match self.state.viewer.query(Query::Attachments) {
                    Answer::Attachments(files) => files,
                    _ => Vec::new(),
                };
                // §14.13.2's files outside the document follow either arrangement, as rows with
                // no save action (ADR 2799).
                let external = match self.state.viewer.query(Query::ExternalFiles) {
                    Answer::ExternalFiles(external) => external,
                    _ => Vec::new(),
                };
                match self.state.viewer.query(Query::Collection) {
                    Answer::Collection {
                        collection,
                        initial,
                        order,
                    } => {
                        let mut rows = collection_rows(&collection, &initial, &order, &files);
                        rows.extend(external_rows(&external));
                        rows
                    }
                    _ => file_rows(&files, &external),
                }
            }
            // The one moment this window reads Table 349, so the tab's name is taken from the same
            // answer rather than from a second decode of §14.3.2's stream (ADR 1275).
            Tab::Document => match self.state.viewer.query(Query::Properties) {
                Answer::Properties {
                    information,
                    metadata,
                } => {
                    let label =
                        viewer_host::documents::titled(&information, &self.state.showing.path);
                    self.state
                        .documents
                        .relabel(self.state.documents.focused(), label);
                    self.documents_moved = true;
                    let offered = viewer_host::about::title_offered(
                        &self.state.viewer,
                        &information,
                        metadata.as_ref(),
                    );
                    let mut rows = viewer_host::about::rows(
                        &information,
                        metadata.as_ref(),
                        offered.as_deref(),
                    );
                    let in_sight = self.the_changes_are_in_sight();
                    rows.extend(self.state.change_rows(in_sight));
                    rows
                }
                _ => property_rows(&pdf_model::metadata::Information::default(), None),
            },
        }
    }

    /// Opens the panel a document that has just come to the front asks for, or leaves the panels
    /// hidden where it asks for none.
    ///
    /// The rule is [`Tab::at_opening`]'s, as in the other windows. Decided once per opening, so `o`
    /// and the tab a person chose decide from then on (ADR 9772).
    fn open_on_the_asked_panel(&mut self) {
        let Some(mode) = self.opening_mode.take() else {
            return;
        };
        let collection = match self.state.viewer.query(Query::Collection) {
            Answer::Collection { collection, .. } => Some(collection),
            _ => None,
        };
        let tab = Tab::at_opening(mode, collection.as_ref());
        self.panel_shown = tab.is_some();
        self.panel_asked = tab;
        self.update.window = true;
    }

    /// Whether the panel that holds *What I Changed* is on the screen, turned to.
    fn the_changes_are_in_sight(&self) -> bool {
        self.panel_shown && self.panel_tab == Tab::Document.index()
    }

    /// Builds the panels owed, *What I Changed* among them where it is in sight and has moved.
    pub(super) fn build_the_panels_owed(&mut self) {
        if self.state.follow_the_title() {
            self.documents_moved = true;
            self.update.chrome = true;
        }
        let in_sight = self.the_changes_are_in_sight();
        self.state.owe_the_changes(in_sight);
        let files = self.panel_shown && self.panel_tab == Tab::Files.index();
        self.look_for_every_file(files);
        let owed = self.state.take_the_panels_owed();
        self.build_the_panels(&owed);
    }

    /// The panel's tab `tab` is in front now, by a person's press or by [`Self::panel_wanted`].
    pub(crate) fn panel_turned_to(&mut self, tab: usize) {
        self.panel_tab = tab;
        self.build_the_panels_owed();
    }

    /// The list of pages goes back into the panel, where it was the grid: whether it was.
    pub(super) fn grid_goes(&mut self) -> bool {
        let was = std::mem::take(&mut self.state.showing.grid).is_open();
        self.update.grid |= was;
        was
    }

    /// Puts the panel up, turned to `tab`.
    pub(super) fn show_panel(&mut self, tab: Tab) {
        self.grid_goes();
        self.panel_shown = true;
        self.panel_asked = Some(tab);
        self.build_the_panels_owed();
        self.update.window = true;
    }

    /// The *What I Changed* of the *Edit* menu: the panel at that list, with the keyboard on its newest
    /// line (ADR 11280).
    pub(super) fn show_the_changes(&mut self) {
        self.grid_goes();
        self.panel_shown = true;
        self.panel_asked = Some(Tab::Document);
        self.panel_tab = Tab::Document.index();
        self.build_the_panels_owed();
        self.update.window = true;
        self.update.changes = true;
    }

    /// Builds every panel from its own answer.
    pub(super) fn build_panels(&mut self) {
        self.build_the_panels(Tab::ALL);
    }

    /// Builds these panels from their own answers, and has the C++ side show them and no others,
    /// so that a page turn that moves the files list leaves the outline scrolled and opened as the
    /// reader left it.
    pub(super) fn build_the_panels(&mut self, tabs: &[Tab]) {
        if tabs.len() == Tab::ALL.len() {
            self.open_on_the_asked_panel();
        }
        for &tab in tabs {
            let rows = self.panel_of(tab);
            if let Some(empty) = self.panels_empty.get_mut(tab.index()) {
                *empty = viewer_host::panel::why_empty(tab, &rows);
            }
            let rows = flatten(&rows);
            self.state.trace.say(
                Topic::Panel,
                format_args!("{}: {} row(s)", tab.label(), rows.len()),
            );
            if let Some(tree) = self.trees.get_mut(tab.index()) {
                *tree = rows;
            }
            self.update.panels |= panel_bit(tab);
        }
        if tabs.len() == Tab::ALL.len() {
            self.state.panels_built();
        }
    }

    /// One tree's rows, where the number names one.
    fn tree(&self, tree: u8) -> Option<&Vec<Flat>> {
        self.trees.get(usize::from(tree))
    }

    /// One row of one tree, where both indices name one.
    fn flat(&self, tree: u8, index: usize) -> Option<&Flat> {
        self.tree(tree).and_then(|rows| rows.get(index))
    }
}

/// The bit of `QtUpdate::panels` that says one panel is to be shown again: its place in
/// [`Tab::ALL`], which `every_panel_has_the_bit_of_its_place` holds it to.
pub(super) const fn panel_bit(tab: Tab) -> u8 {
    match tab {
        Tab::Contents => 0b1,
        Tab::Pages => 0b10,
        Tab::Comments => 0b100,
        Tab::Finds => 0b1000,
        Tab::Layers => 0b1_0000,
        Tab::Files => 0b10_0000,
        Tab::Articles => 0b100_0000,
        Tab::Document => 0b1000_0000,
    }
}

/// A tree of rows, depth first, with each row's depth beside it.
pub(super) fn flatten(rows: &[PanelRow]) -> Vec<Flat> {
    let mut flat = Vec::new();
    push_rows(rows, 0, false, &mut flat);
    flat
}

/// Which place in [`Tab::ALL`] §12.3.4's panel is, which is the one the C++ builds a list at.
///
/// A function rather than a literal in `window.cpp` so that the order of the panels is stated once:
/// a panel inserted before §12.3.4's moves this number, and a window with it written down would put
/// a `QListView` where a `QTreeView` belongs.
pub(super) fn pages_panel_index() -> u8 {
    u8::try_from(Tab::Pages.index()).unwrap_or(u8::MAX)
}

/// One of the panel's miniatures as the bridge carries it, or the empty row a page or file that
/// states none is.
///
/// Four bytes a sample, the layout the C++ side builds its `QImage` from. The picture is copied
/// out whatever its layout (see [`Host::page_row`]), and a one-byte image is expanded in that
/// copy rather than beside it (ADR 6453).
///
/// **An image whose samples do not fill its dimensions crosses as no picture.** `pdf_render::Image`
/// has public fields, and the C++ side builds a `QImage` that reads `width * height * 4` bytes, so a
/// short buffer would be read past its end in unconfined C++ (`Image::is_consistent` names that
/// boundary). This is the first of two checks; `window.cpp`'s `rgbaFits` is the second, on the side
/// that does the reading. The refusal is said on the terminal there (ADR 7737).
pub(crate) fn qt_page(label: String, image: Option<&pdf_render::Image>) -> QtPage {
    match image.filter(|image| image.is_consistent()) {
        Some(image) => QtPage {
            label,
            width: image.width,
            height: image.height,
            pixels: image.rgba_samples().into_owned(),
            waiting: false,
        },
        None => QtPage {
            label,
            width: 0,
            height: 0,
            pixels: Vec::new(),
            waiting: false,
        },
    }
}

/// One level of the tree and everything under it, `within` a line of *What I Changed* or not.
fn push_rows(rows: &[PanelRow], depth: u32, within: bool, into: &mut Vec<Flat>) {
    // `PanelRow::languages` — §14.9.2.1's language of an outline entry or a layer name — do not
    // cross: Qt's item views give a row's accessible interface no locale a model can set, and a
    // `QLocale` on the view would state one language for every panel. Said here rather than
    // carried to a role nothing reads.
    for row in rows {
        let (action, on, locked) = match &row.action {
            RowAction::Inert => (0, false, false),
            RowAction::Activate(_) => (1, false, false),
            RowAction::Toggle { on, locked, .. } => (2, *on, *locked),
            RowAction::Extract { .. } => (3, false, false),
            RowAction::ShowChange(_)
            | RowAction::BackTo(_)
            | RowAction::TakeOut(_)
            | RowAction::CopyChanges => (4, false, false),
            RowAction::Type { .. } => (5, false, false),
            RowAction::Say { .. } | RowAction::TakeOutKnown(_) | RowAction::SaveKnown => {
                (6, false, false)
            }
        };
        let all_known = row.label == viewer_host::about::ALL_THAT_IS_KNOWN;
        // What is asked under one of *About*'s fields is a sentence, with no column for a second half.
        let asked = depth > 0 && (matches!(action, 5 | 6) || row.note);
        let beneath = within || row.change.is_some() || all_known || asked;
        into.push(Flat {
            row: QtRow {
                label: row.label.clone(),
                detail: row.detail.clone().unwrap_or_default(),
                depth,
                expanded: row.expanded,
                action,
                on,
                locked,
                note: row.note,
                emphasis: row.emphasis,
                inked: row.style.is_some(),
                ink: row.style.map_or(0, |style| {
                    let [red, green, blue] = style.ink;
                    u32::from_be_bytes([0, red, green, blue])
                }),
                italic: row.style.is_some_and(|style| style.italic)
                    || row.change.is_some_and(|change| change.saved),
                bold: row.style.is_some_and(|style| style.bold),
                headings: row.cells.iter().map(|cell| cell.heading.clone()).collect(),
                values: row.cells.iter().map(|cell| cell.value.clone()).collect(),
                icon: row
                    .picture
                    .map_or_default(|picture| Icon::theme_name(picture.kind()))
                    .to_owned(),
                picture: match row.picture {
                    None => 0,
                    Some(viewer_host::panel::Picture::Icon(_)) => 1,
                    Some(viewer_host::panel::Picture::Thumbnail(_)) => 2,
                    Some(viewer_host::panel::Picture::Preview(_)) => 3,
                },
                key: match (&row.action, row.change) {
                    (RowAction::Extract { name }, _) => name.clone(),
                    (_, Some(change)) => format!("{}.{}", change.at.edits, change.at.acts),
                    // The one line of *About* that stays open while its things are taken out.
                    _ if all_known => "known".to_owned(),
                    _ => String::new(),
                },
                typed: match &row.action {
                    RowAction::Type { value, .. } => value.clone(),
                    _ => String::new(),
                },
                beneath,
                pictured: row.change.is_some_and(|change| change.pictured),
                stands: match row.change.map(|change| change.stands) {
                    None | Some(Stands::Done) => 0,
                    Some(Stands::TakenBack) => 1,
                    Some(Stands::TakenOut) => 2,
                },
            },
            action: row.action.clone(),
        });
        push_rows(&row.children, depth.saturating_add(1), beneath, into);
    }
}

/// The colour an outline entry stating `ink` is drawn in on `ground`, all three `0xRRGGBB`; 0 is the
/// window's own colour for text.
pub(crate) fn outline_ink(ink: u32, ground: u32) -> u32 {
    let parts = |colour: u32| {
        let [_, red, green, blue] = colour.to_be_bytes();
        [red, green, blue]
    };
    let style = viewer_host::ItemStyle {
        ink: parts(ink),
        italic: false,
        bold: false,
    };
    style.ink_on(parts(ground)).map_or(0, |[red, green, blue]| {
        u32::from_be_bytes([0, red, green, blue])
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pdf_render::{Image, SampleAlpha, SampleLayout};

    /// A miniature held one byte a sample crosses the bridge as its four-byte twin does (ADR
    /// 6453): grey, and a coverage under a paint whose alpha is partial.
    #[test]
    fn a_one_byte_miniature_crosses_as_its_twin() {
        for layout in [
            SampleLayout::Grey,
            SampleLayout::Coverage {
                paint: [200, 30, 90, 180],
            },
        ] {
            let one_byte = Image {
                width: 3,
                height: 2,
                data: Arc::new(vec![0, 255, 7, 90, 128, 33]),
                layout,
                interpolate: false,
                sample_alpha: SampleAlpha::Shape,
            };
            let twin = Image {
                data: Arc::new(one_byte.rgba_samples().into_owned()),
                layout: SampleLayout::Rgba,
                ..one_byte.clone()
            };
            let crossed = |image: &Image| {
                let page = super::qt_page(String::new(), Some(image));
                (page.width, page.height, page.pixels)
            };
            assert_eq!(crossed(&one_byte), crossed(&twin), "{layout:?}");
        }
    }

    /// 2364-D09: a miniature whose buffer is shorter than its dimensions — four bytes for a 2x2
    /// picture — crosses as no picture, and one exactly as long as they say crosses whole.
    #[test]
    fn a_miniature_shorter_than_its_dimensions_crosses_as_none() {
        let short = Image {
            width: 2,
            height: 2,
            data: Arc::new(vec![1, 2, 3, 4]),
            layout: SampleLayout::Rgba,
            interpolate: false,
            sample_alpha: SampleAlpha::Shape,
        };
        let page = super::qt_page("1".to_owned(), Some(&short));
        assert_eq!((page.width, page.height, page.pixels.len()), (0, 0, 0));
        assert_eq!(page.label, "1", "the row keeps its label");
        let whole = Image {
            data: Arc::new(vec![9; 16]),
            ..short
        };
        let page = super::qt_page(String::new(), Some(&whole));
        assert_eq!((page.width, page.height, page.pixels.len()), (2, 2, 16));
    }

    /// Black asks for nothing and is the theme's own text; a dark blue on a dark ground is drawn
    /// lighter, and one that can be read is drawn as the file has it (ADR 11165).
    #[test]
    fn an_outline_entrys_colour_is_chosen_for_its_ground() {
        assert_eq!(super::outline_ink(0, 0x001e_1e1e), 0);
        assert_eq!(super::outline_ink(0, 0x00ff_ffff), 0);
        assert_eq!(super::outline_ink(0x0000_008b, 0x00ff_ffff), 0x0000_008b);
        let lighter = super::outline_ink(0x0000_008b, 0x001e_1e1e);
        assert!(lighter & 0xff > 0x8b, "{lighter:06x}");
    }
}
