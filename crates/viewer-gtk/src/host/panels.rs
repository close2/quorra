//! The panels: their rows, built when a panel is first shown, and what a press on a row does.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query};

use viewer_host::answering::NotYet;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::page_choice::{Came, in_a_window};
use viewer_host::panel::{self, RowAction, Tab};
use viewer_host::step_pictures::{self, LOOK};
use viewer_host::trace::Topic;
use viewer_host::{page_grid, page_pictures};

use crate::{page, pages, tree};

use super::input::{key_pressed, modifiers};
use super::{DOCUMENT, Host, Panel, with};

impl Host {
    /// What one of [`Tab`]'s panels holds, once its answer has been asked for.
    ///
    /// **The match below is exhaustive over [`Tab`] on purpose**, and it is this host's half of
    /// `doc/todo/30`'s "all three hosts stay level": a panel added to `viewer_host::Tab` fails to
    /// compile here, in `viewer-qt` and in `viewer-ui` until each supplies a widget for it. It is
    /// [`viewer_host::Key`]'s mechanism applied to the other thing a window shows (ADR 0526).
    ///
    /// [`viewer_host::Key`]: viewer_host::Key
    fn panel_of(&mut self, tab: Tab) -> Panel {
        match tab {
            // Not while the launch document's outline is being read off this thread: asking here
            // would read it on GTK's, in front of page one. Its arrival builds this panel again.
            Tab::Contents
                if self
                    .state
                    .preparing
                    .as_ref()
                    .is_some_and(viewer_host::Preparing::reads_the_outline)
                    && self.state.documents.focused() == DOCUMENT =>
            {
                Panel::Rows(vec![panel::PanelRow::saying(panel::READING_THE_OUTLINE)])
            }
            Tab::Contents if self.state.outline_waits() => {
                Panel::Rows(vec![panel::PanelRow::saying(panel::READING_THE_OUTLINE)])
            }
            // The three panels whose whole content is one answer, in the confined window's words
            // as well (ADR 5189).
            Tab::Contents | Tab::Layers | Tab::Articles => {
                Panel::Rows(panel::rows(tab, &self.state.viewer).unwrap_or_default())
            }
            // §12.3.4 is a page count and a picture per row rather than a tree — see `crate::pages`
            // for why the count is all that crosses here.
            Tab::Pages => Panel::Pages(match self.state.viewer.query(Query::PageCount) {
                Answer::Count(count) => count,
                _ => 0,
            }),
            Tab::Comments => Panel::Comments,
            Tab::Finds => Panel::Finds,
            Tab::Files => Panel::Rows(self.file_rows()),
            // The one moment this window reads Table 349, so the tab's name is taken from the same
            // answer rather than from a second decode of §14.3.2's stream (ADR 1275).
            Tab::Document => Panel::Rows(match self.state.viewer.query(Query::Properties) {
                Answer::Properties {
                    information,
                    metadata,
                } => {
                    self.name_the_tab(&information);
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
                _ => panel::property_rows(&pdf_model::metadata::Information::default(), None),
            }),
        }
    }

    /// §7.11.4's embedded files, arranged as §12.3.5 says to where the document states a
    /// collection, by `viewer_host::panel::files_panel`, which the confined window's panel reads
    /// from its worker's answers (ADR 5301).
    fn file_rows(&self) -> Vec<panel::PanelRow> {
        let files = match self.state.viewer.query(Query::Attachments) {
            Answer::Attachments(files) => files,
            _ => Vec::new(),
        };
        let external = match self.state.viewer.query(Query::ExternalFiles) {
            Answer::ExternalFiles(external) => external,
            _ => Vec::new(),
        };
        match self.state.viewer.query(Query::Collection) {
            Answer::Collection {
                collection,
                initial,
                order,
            } => panel::files_panel(
                &files,
                &external,
                Some((&collection, &initial, order.as_slice())),
            ),
            _ => panel::files_panel(&files, &external, None),
        }
    }

    /// Builds every panel from its own answer.
    pub(super) fn build_panels(&mut self) {
        self.miniatures.borrow_mut().clear();
        self.previews.borrow_mut().clear();
        // Another document's switches, or none yet.
        self.layer_switches = tree::Switches::default();
        self.changes = None;
        self.dedicate_to_the_collection();
        for tab in Tab::ALL {
            self.rebuild_panel(*tab);
        }
        self.state.panels_built();
    }

    /// Builds the panels owed, where the core has the window's document in front
    /// (`WindowState::take_the_panels_owed`).
    pub(super) fn build_the_panels_owed(&mut self) {
        self.look_at_the_comments_soon();
        self.look_at_the_finds_soon();
        if self.state.follow_the_title() {
            self.show_the_tab_s_name();
        }
        let in_sight = self.the_changes_are_in_sight();
        self.state.owe_the_changes(in_sight);
        self.look_at_the_steps_soon();
        self.look_at_the_pages_soon();
        self.look_for_every_file(self.is_in_sight(Tab::Files));
        let owed = self.state.take_the_panels_owed();
        if owed.len() == Tab::ALL.len() {
            self.build_panels();
            return;
        }
        for tab in owed {
            // Kept by file name, and two pages may each carry a file of one name.
            if tab == Tab::Files {
                self.previews.borrow_mut().clear();
            }
            self.rebuild_panel(tab);
        }
    }

    /// The first page is up: a panel that was left for after it is built at the loop's next turn.
    pub(super) fn build_what_waited(&mut self) {
        if self.state.owe_what_waited() {
            let me = self.me.clone();
            glib::idle_add_local_once(move || with(&me, Self::build_the_panels_owed));
        }
    }

    /// The list of all that is known about the file, beside the document.
    fn save_what_is_known(&mut self) {
        let said = viewer_host::about::saved_beside(&self.state.viewer, &self.state.showing.path);
        self.say(&said);
    }

    /// Whether the panel that holds *What I Changed* is on the screen, turned to.
    fn the_changes_are_in_sight(&self) -> bool {
        self.is_in_sight(Tab::Document)
    }

    /// Whether the panel `tab` is on the screen, turned to.
    fn is_in_sight(&self, tab: Tab) -> bool {
        self.ui
            .slots
            .get(tab.index())
            .is_some_and(WidgetExt::is_mapped)
    }

    /// A look at the pictures beside what was changed, where it is seen: once the rows that just came have
    /// been laid out, before which nobody knows which of them are in sight.
    pub(super) fn look_at_the_steps_soon(&mut self) {
        if self.steps_armed || self.changes.is_none() || !self.the_changes_are_in_sight() {
            return;
        }
        self.steps_armed = true;
        let me = self.me.clone();
        glib::timeout_add_local_once(LOOK, move || with(&me, Self::look_at_the_steps));
    }

    fn look_at_the_steps(&mut self) {
        self.steps_armed = false;
        let Some(kept) = self
            .changes
            .as_ref()
            .filter(|_| self.the_changes_are_in_sight())
        else {
            self.state.showing.steps.leave();
            return;
        };
        let in_sight = kept.steps_in_sight();
        #[expect(clippy::cast_precision_loss, reason = "a display's scale factor")]
        let scale = self.ui.page_area.scale_factor() as f32;
        if step_pictures::attend_in(self, in_sight, scale)
            && let Some(kept) = &self.changes
        {
            kept.show_the_steps(&self.state.showing.steps);
        }
        if self.state.showing.steps.wants_a_look() {
            self.look_at_the_steps_soon();
        }
    }

    /// The *What I Changed* of the *Edit* menu: the panel at that list, with the keyboard on its newest
    /// line (ADR 11280).
    pub(super) fn show_the_changes(&mut self) {
        self.state.showing.grid = page_grid::Stands::InThePanel;
        self.panel_wanted = true;
        self.ui
            .tabs
            .set_current_page(Some(notebook_page(Tab::Document)));
        self.apply_chrome();
        let me = self.me.clone();
        // After the panel has come on to the screen, which is when its list is filled.
        glib::idle_add_local_once(move || {
            with(&me, |host| {
                host.build_the_panels_owed();
                if let Some(kept) = &host.changes {
                    kept.enter_the_changes();
                }
            });
        });
    }

    /// Builds one panel from its own answer, replacing whatever its slot held.
    ///
    /// Every panel at launch, and one alone where the answer it was built from has moved:
    /// §7.11.4's files tab at `Event::AttachmentsChanged`.
    pub(super) fn rebuild_panel(&mut self, tab: Tab) {
        let act = self.row_sink();
        let filled = self.panel_of(tab);
        self.state.panel_is_built(tab);
        // The list of layers stays where the person scrolled and opened it when only its switches
        // moved, the one just pressed among them.
        if let (Tab::Layers, Panel::Rows(rows)) = (tab, &filled)
            && self.layer_switches.follow(rows)
        {
            return;
        }
        if let (Tab::Document, Panel::Rows(rows), Some(kept)) = (tab, &filled, &mut self.changes)
            && kept.follow(rows)
        {
            return;
        }
        let Some(slot) = self.ui.slots.get(tab.index()) else {
            return;
        };
        dim_the_empty(
            &self.ui.tabs,
            slot,
            match &filled {
                Panel::Rows(rows) => panel::why_empty(tab, rows),
                Panel::Pages(0) => tab.nothing(),
                // Not known before it is seen, since it is read then.
                Panel::Pages(_) | Panel::Comments | Panel::Finds => None,
            },
        );
        let leave = self.leave_sink();
        // The list of pages is kept.
        while let Some(child) = slot.first_child().filter(|_| tab != Tab::Pages) {
            slot.remove(&child);
        }
        match &filled {
            Panel::Rows(rows) => {
                self.state.trace.say(
                    Topic::Panel,
                    format_args!("{}: {} row(s)", tab.label(), rows.len()),
                );
                let pictures = self.preview_sink();
                // §12.3.6's `FreeForm` is the one named layout that is not a list of rows —
                // "thumbnails … displayed at a random location on the view" — so it gets a
                // surface with places on it rather than a `GtkListView` (ADR 1251).
                if tab == Tab::Files && self.scatters_the_files() {
                    slot.append(&tree::scatter(rows, &act, &pictures));
                } else {
                    let switches = tree::Switches::default();
                    let (widget, kept) = tree::tree(rows, &act, &pictures, &switches, &leave);
                    slot.append(&widget);
                    if tab == Tab::Layers {
                        self.layer_switches = switches;
                    }
                    if tab == Tab::Document {
                        let me = self.me.clone();
                        kept.when_it_moves(move || {
                            // From the loop: the list is laid out within something the host is doing.
                            let me = me.clone();
                            glib::idle_add_local_once(move || {
                                with(&me, Self::look_at_the_steps_soon);
                            });
                        });
                        self.changes = Some(kept);
                    }
                }
            }
            Panel::Comments => self.put_up_the_comments(),
            Panel::Finds => self.put_up_the_finds(),
            Panel::Pages(count) => {
                self.state.trace.say(
                    Topic::Panel,
                    format_args!("{}: {count} page(s), miniatures on demand", tab.label()),
                );
                self.put_up_the_pages();
            }
        }
    }

    /// The list of pages with the document's pages in it. The list itself is made once.
    fn put_up_the_pages(&mut self) {
        let list = if let Some(list) = &self.page_list {
            Rc::clone(list)
        } else {
            let list = pages::PageList::new(&self.page_sink(), &self.acts_on_pages());
            list.lay_out(
                self.state.showing.grid.is_open(),
                page_grid::side(self.state.showing.grid, self.state.grid_size),
            );
            if let Some(slot) = self.ui.slots.get(Tab::Pages.index()) {
                slot.append(list.widget());
            }
            self.page_list = Some(Rc::clone(&list));
            list
        };
        let document = self.state.documents.focused();
        let another = self.pages_of.replace(document) != Some(document);
        // What is kept of a page's row is of the page that stood there.
        self.miniatures.borrow_mut().clear();
        list.fill(in_a_window::choice(&mut self.state), another);
        self.look_at_the_pages_soon();
    }

    /// The list of pages stands in the document's place, or in the panel, as large as its pages are to be.
    pub(super) fn lay_out_the_pages(&mut self) {
        let stands = self.state.showing.grid;
        let open = stands.is_open();
        if open && self.page_list.is_none() {
            self.rebuild_panel(Tab::Pages);
        }
        let Some(list) = self.page_list.clone() else {
            return;
        };
        let place = &self.ui.beside;
        let slot = self.ui.slots.get(Tab::Pages.index());
        let (widget, parent) = (list.widget(), list.widget().parent());
        let is_there = parent.as_ref() == Some(place.upcast_ref());
        if is_there != open {
            let room = if open { Some(place) } else { slot };
            if let (Some(from), Some(room)) = (
                parent.and_then(|parent| parent.downcast::<gtk4::Box>().ok()),
                room,
            ) {
                from.remove(widget);
                room.append(widget);
            }
            self.ui.page_area.set_visible(!open);
        }
        list.lay_out(open, page_grid::side(stands, self.state.grid_size));
        self.look_at_the_pages_soon();
    }

    /// A look at the pictures of the pages in sight, once what just came into sight has been laid out.
    fn look_at_the_pages_soon(&mut self) {
        if self.pages_armed || self.page_list.as_ref().is_none_or(|list| !list.is_seen()) {
            return;
        }
        self.pages_armed = true;
        let me = self.me.clone();
        glib::timeout_add_local_once(page_pictures::LOOK, move || {
            with(&me, Self::look_at_the_pages);
        });
    }

    fn look_at_the_pages(&mut self) {
        self.pages_armed = false;
        let Some(list) = self.page_list.clone().filter(|list| list.is_seen()) else {
            self.state.page_pictures.leave();
            return;
        };
        let side = page_grid::side(self.state.showing.grid, self.state.grid_size);
        #[expect(clippy::cast_precision_loss, reason = "a display's scale factor")]
        let scale = list.widget().scale_factor() as f32;
        // The list asks for the rows that have one, which needs the host free.
        let came = page_pictures::attend_in(self, list.in_sight(), side, scale);
        if !came.is_empty() {
            glib::idle_add_local_once(move || list.pictures_came(&came));
        }
        if self.state.page_pictures.wants_a_look() || !self.state.presented {
            self.look_at_the_pages_soon();
        }
    }

    /// The list of pages shows what is chosen now.
    pub(super) fn show_what_is_chosen(&mut self) {
        if let Some(list) = self.page_list.clone() {
            list.show(in_a_window::choice(&mut self.state));
        }
    }

    /// What is done in the list of pages, told to the rules every window has.
    fn acts_on_pages(&self) -> pages::Acts {
        let me = self.me.clone();
        let leave = self.leave_sink();
        Rc::new(move |act| {
            let mut came = Came::Here;
            with(&me, |host| match act {
                pages::Act::Press(page, held) => in_a_window::press(host, page, modifiers(held)),
                pages::Act::PressTwice(page, held) => {
                    if page_grid::press_twice(host, page, modifiers(held)) {
                        came = Came::Read(page);
                    }
                }
                pages::Act::Release(dragged) => in_a_window::release(host, dragged),
                pages::Act::Drag(at) => {
                    in_a_window::drag(host, at);
                }
                // GTK has reckoned the keys held in already.
                pages::Act::Round(inside) => {
                    in_a_window::round(host, Some(&inside), viewer_host::Modifiers::NONE);
                    in_a_window::round(host, None, viewer_host::Modifiers::NONE);
                }
                pages::Act::Key(key, held, rows) => {
                    came = key_pressed(key).map_or(Came::NotHere, |key| {
                        in_a_window::key(host, key, modifiers(held), rows)
                    });
                }
                // What it was as this was said may be past: a change of document takes the list from the
                // screen and puts it back.
                pages::Act::Seen => {
                    let seen = host.page_list.as_ref().is_some_and(|list| list.is_seen());
                    page_grid::seen(host, seen);
                    host.look_at_the_pages_soon();
                }
                pages::Act::Moved => host.look_at_the_pages_soon(),
                pages::Act::Size(side) => page_grid::size(host, side),
                pages::Act::Step(larger) => {
                    page_grid::step(host, larger);
                }
            });
            if matches!(came, Came::Read(_) | Came::Leave) {
                leave();
            }
            came != Came::NotHere
        })
    }

    /// What Enter in a list ends in: the keyboard back on the page (ADR 10758 point 5).
    fn leave_sink(&self) -> Rc<dyn Fn()> {
        let page = self.ui.page_area.downgrade();
        Rc::new(move || {
            if let Some(page) = page.upgrade() {
                page.grab_focus();
            }
        })
    }

    /// §12.3.4: one page's label and miniature, asked for when the list is about to draw that row.
    ///
    /// The decode is here rather than in `build_panels` because that is the whole of `CLAUDE.md`
    /// principle 2's rule reaching this panel — a loop over the page count would have moved the eager work
    /// out of the launch path rather than out of the program. [`viewer_host::Miniatures`] bounds
    /// what is kept afterwards.
    ///
    /// The cache is beside the host rather than in it so that a `GtkListView` binding a row while
    /// the host is borrowed still gets its picture: `bind` fires from GTK's layout, which a
    /// `set_start_child` or a `set_current_page` inside a command can start.
    fn page_sink(&self) -> Rc<dyn Fn(usize) -> pages::Answer> {
        let me = self.me.clone();
        let held = Rc::clone(&self.miniatures);
        let trace = self.state.trace;
        Rc::new(move |index| {
            // A host that is gone answers nothing ever again, and the row is not asked again.
            let Some(host) = me.upgrade() else {
                return pages::Answer::Gone;
            };
            // A row bound while the host is held — a tab arriving moves the view between notebook
            // pages from inside a command — is answered `Busy`, and `pages::bind` asks for it
            // again from the idle queue once the command has unwound, and at growing waits after
            // that (ADR 4594). Traced rather than printed: the row is drawn with its `/Thumb` a
            // moment later, so there is nothing to tell a reader.
            let Ok(host) = host.try_borrow() else {
                trace.say(
                    Topic::Panel,
                    format_args!(
                        "the host was busy, so page {}'s row is asked for again once it is free",
                        index.saturating_add(1)
                    ),
                );
                return pages::Answer::Busy;
            };
            // What the viewer has not said yet is asked for again like a host that is held: a row made now
            // would be kept without its picture.
            let asked = [Query::PageLabel(index), Query::Thumbnail(index)];
            let unknown = asked
                .iter()
                .filter(|query| !host.state.viewer.knows(**query));
            if !held.borrow().holds(index) && unknown.count() > 0 {
                return pages::Answer::Busy;
            }
            let kept = held.borrow_mut().row(index, || {
                let entry = viewer_host::page_entry(&host.state.viewer, index);
                viewer_host::Held {
                    label: entry.label,
                    picture: entry.thumbnail.as_ref().and_then(|image| {
                        page::thumbnail(image)
                            .inspect_err(|error| {
                                viewer_host::say!(
                                    "note: the small picture of page {index} cannot be shown: \
                                     {error}"
                                );
                            })
                            .ok()
                    }),
                }
            });
            // This program's own picture of the page as it is now, where there is one already.
            let drawn = host.state.page_pictures.picture(index);
            pages::Answer::Row(
                match drawn.and_then(|drawn| page::thumbnail(&drawn.image()).ok()) {
                    Some(picture) => Rc::new(viewer_host::Held {
                        label: kept.label.clone(),
                        picture: Some(picture),
                    }),
                    None => kept,
                },
            )
        })
    }

    /// What a tree row does when a person acts on it.
    /// Table 158's `/Direction` `N`: the whole window region to the file navigation view.
    ///
    /// §12.3.5.1, Table 158:
    ///
    /// > N indicates that the window is not split. The entire window region shall be dedicated to
    /// > the file navigation view.
    ///
    /// The page's half of the splitter is taken out by [`Self::apply_chrome`], which knows whether
    /// the panel is on the screen to have the window. The files panel is opened with the document,
    /// because a window dedicated to a view a person cannot see would be obeying the letter of the
    /// sentence and none of it (ADR 1252), and is the person's to put away after (ADR 9772).
    fn dedicate_to_the_collection(&mut self) {
        let collection = match self.state.viewer.query(Query::Collection) {
            Answer::Collection { collection, .. } => Some(collection),
            _ => None,
        };
        self.open_on_the_asked_panel(collection.as_ref());
        self.files_take_the_window = collection.as_ref().is_some_and(panel::whole_window);
        self.apply_chrome();
    }

    /// Opens the panel a document that has just come to the front asks for, or leaves the panels
    /// hidden where it asks for none.
    ///
    /// The rule is `viewer_host::panel::Tab::at_opening`'s, the confined window's too (ADR 5317):
    /// Table 29's `/PageMode` where it names a panel, and otherwise §12.3.5's files panel wherever
    /// the collection's Table 153 `/View` is not `H`, which states that the view "shall be initially
    /// hidden". `UseNone`'s "\[n]either document outline nor thumbnail images visible" leaves the
    /// notebook out. Runs once per opening, so `o` decides from then on (ADR 5333).
    fn open_on_the_asked_panel(&mut self, collection: Option<&pdf_model::collection::Collection>) {
        let Some(mode) = self.opening_mode.take() else {
            return;
        };
        let tab = Tab::at_opening(mode, collection);
        self.panel_wanted = tab.is_some();
        if let Some(tab) = tab {
            self.ui.tabs.set_current_page(Some(notebook_page(tab)));
        }
    }

    /// Whether the files panel is drawing §12.3.6's `FreeForm` scatter rather than a list.
    ///
    /// Asked of the same answer the rows were built from, because a surface and a list are two
    /// widgets and only one of them is built: "thumbnails … displayed at a random location on the
    /// view" is not a `GtkListView` (ADR 1251).
    fn scatters_the_files(&self) -> bool {
        match self.state.viewer.query(Query::Collection) {
            Answer::Collection { collection, .. } => {
                panel::presentation(&collection) == panel::Mode::FreeForm
            }
            _ => false,
        }
    }

    /// §12.3.6's preview picture for one attachment, decoded when a row is bound.
    ///
    /// `page_sink`'s shape and its reasoning: GTK binds the rows it lays out, so a collection of
    /// a hundred files opens the embedded documents of the rows on the screen and no others.
    /// A file that states no §12.3.4 `/Thumb` on its first page is held as one, so the same
    /// document is not opened again on the next bind (ADR 1251).
    fn preview_sink(&self) -> tree::Previews {
        let me = self.me.clone();
        let held = Rc::clone(&self.previews);
        Rc::new(move |name: &str| {
            let Some(host) = me.upgrade() else {
                return tree::Preview::Drawn(None);
            };
            // Asked again once the host is free, as `page_sink`'s rows are: GTK binds a row once,
            // and a preview answered `Busy` is fetched by `tree`'s retry rather than lost.
            let Ok(host) = host.try_borrow() else {
                return tree::Preview::Busy;
            };
            // One the viewer has not said yet is asked again in the same way.
            match held.borrow_mut().picture_heard(name, || {
                let image = panel::attachment_preview(&host.state.viewer, name)?;
                Ok(image.and_then(|image| {
                    page::thumbnail(&image)
                        .inspect_err(|error| {
                            viewer_host::say!("note: cannot show {name:?}'s preview: {error}");
                        })
                        .ok()
                }))
            }) {
                Ok(picture) => tree::Preview::Drawn(picture.cloned()),
                Err(NotYet) => tree::Preview::Busy,
            }
        })
    }

    pub(super) fn row_sink(&self) -> Rc<dyn Fn(&RowAction)> {
        let me = self.me.clone();
        Rc::new(move |action| {
            let action = action.clone();
            with(&me, |host| {
                let command = match action {
                    RowAction::Activate(object) => Command::Activate(object),
                    RowAction::Toggle { group, on, .. } => {
                        host.switch_the_layer(group, on);
                        return;
                    }
                    RowAction::Extract { name } => Command::Extract { name },
                    RowAction::ShowChange(at) => Command::ShowChange(at),
                    RowAction::BackTo(at) => Command::BackTo(at),
                    RowAction::TakeOut(at) => Command::TakeOut(at),
                    RowAction::CopyChanges => {
                        host.copy_the_changes();
                        return;
                    }
                    RowAction::SaveKnown => {
                        host.save_what_is_known();
                        return;
                    }
                    ref said @ (RowAction::Say { .. } | RowAction::TakeOutKnown(_)) => {
                        let Some(command) = viewer_host::about::command(said) else {
                            return;
                        };
                        command
                    }
                    // The tree opens the line to type in, whose Enter is a `Say`.
                    RowAction::Type { .. } | RowAction::Inert => return,
                };
                if host.a_row_may_act() {
                    host.dispatch(command);
                }
            });
        })
    }
}

/// Dims the name of the list in `slot` where there is `nothing` for it, which its tip then says, and
/// lights it where there is something. The list keeps its place and can be turned to, since a finger and
/// a keyboard get no tip and read the reason in it (ADR 11250).
pub(crate) fn dim_the_empty(tabs: &gtk4::Notebook, slot: &gtk4::Box, nothing: Option<&str>) {
    let Some(name) = tabs.tab_label(slot) else {
        return;
    };
    if nothing.is_some() {
        name.add_css_class("dim-label");
    } else {
        name.remove_css_class("dim-label");
    }
    name.set_tooltip_text(nothing);
    name.update_property(&[gtk4::accessible::Property::Description(
        nothing.unwrap_or_default(),
    )]);
}

/// Which of this notebook's pages one of [`Tab`]'s panels is.
///
/// **Exhaustive over [`Tab`] on purpose, and it is a second statement rather than a wrapper around
/// [`Tab::index`].** The notebook's pages are appended in [`Tab::ALL`]'s order and a panel is
/// addressed by its index, so the two ways of naming a panel are two things that can disagree —
/// which is exactly what `every_panel_the_list_states_has_a_page_of_this_notebook` checks. A panel
/// added to `viewer_host::Tab` fails to compile here until this host says where it goes.
pub(crate) const fn notebook_page(tab: Tab) -> u32 {
    match tab {
        Tab::Contents => 0,
        Tab::Pages => 1,
        Tab::Comments => 2,
        Tab::Finds => 3,
        Tab::Layers => 4,
        Tab::Files => 5,
        Tab::Articles => 6,
        Tab::Document => 7,
    }
}

/// Fills *What I Changed* as a person turns to the panel that holds it, which is not kept up to date
/// while nobody sees it (ADR 11280), and has every file looked for as a person turns to the list of
/// files (ADR 11687). A panel up before page one waits for the page, as every other does.
pub(super) fn fill_once_seen(slots: &[gtk4::Box], me: &Weak<RefCell<Host>>) {
    for tab in [Tab::Document, Tab::Files] {
        let Some(slot) = slots.get(tab.index()) else {
            continue;
        };
        let me = me.clone();
        slot.connect_map(move |_| {
            let me = me.clone();
            // The window may be the one that turned to it, and is then in the middle of an act.
            glib::idle_add_local_once(move || {
                with(&me, |host| {
                    if host.state.presented {
                        host.build_the_panels_owed();
                    }
                });
            });
        });
    }
}
