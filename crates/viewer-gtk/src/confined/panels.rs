//! The panels beside the page — §12.3.3's outline, §8.11.4.3's layers, §12.4.3's threads and
//! §14.3.3's properties of one answer each (ADR 5189), and §12.3.4's miniatures a page at a time
//! (ADR 5294) — asked of the worker's viewer and shown in the in-process window's own notebook,
//! trees and page list.
//!
//! The rows are `viewer_host::panel::rows`' and `viewer_host::page_entry`'s, which the in-process
//! window reads from its own viewer, so a panel says the same thing either side of the pipe; a
//! press on a row is the same command, sent to the worker. **A page's row is asked for when GTK
//! binds it**, as the in-process window decodes it then: the row answers
//! [`crate::pages::Answer::Busy`], its page goes out with the next exchange, and the list's own
//! retry draws it from what came back.
//!
//! **§7.11.4's files are listed without their bytes** (ADR 5301): the list, §14.13.2's external
//! files and §12.3.5's collection come with the panels' answers and are arranged by
//! `viewer_host::panel::files_panel`, the in-process window's; a press on a file sends
//! `Command::Extract`, and the bytes cross once, in `Event::Extracted`, to be written by
//! `viewer_host::saving::extracted` as the in-process window writes them. §12.3.6's preview of a
//! file is asked when GTK binds its row and the panel is built again from the rows it showed once
//! the exchange brings it, so a collection's pictures cost one exchange and decode only the rows on
//! the screen.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::prelude::*;
use viewer_core::{Command, PageTarget};
use viewer_host::page_choice::{Came, PageChoice};
use viewer_host::panel::{self, RowAction, Tab};
use viewer_host::panel::{PanelRow, Previews};
use viewer_host::{Held, Miniatures};

use super::ConfinedWindow;
use crate::host::{key_pressed, modifiers};
use crate::pages;

/// The panels this window shows, in the in-process window's order.
pub(super) const SHOWN: &[Tab] = &[
    Tab::Contents,
    Tab::Pages,
    Tab::Comments,
    Tab::Finds,
    Tab::Layers,
    Tab::Files,
    Tab::Articles,
    Tab::Document,
];

/// How wide the panels beside the page are, in logical pixels.
const PANEL_WIDTH: i32 = 360;

/// The panels beside the page: the in-process window's notebook, hidden until the panel's key
/// shows it, so that a window opened without them has the page area's whole width.
#[derive(Debug)]
pub(super) struct Side {
    /// The notebook, one page per panel of [`SHOWN`].
    pub(super) notebook: gtk4::Notebook,
    /// One slot per panel of [`SHOWN`], in its order.
    pub(super) slots: Vec<gtk4::Box>,
    /// The panels whose answers are wanted with the next exchange, which builds those and leaves
    /// the others as the reader scrolled and opened them.
    pub(super) wanted: panel::PanelsOwed,
    /// §12.3.4's rows the worker has answered, beside the window rather than in it so that a row
    /// GTK binds while the window is borrowed still finds its picture, as the in-process window
    /// keeps them; bounded by [`viewer_host::KEPT_MINIATURES`].
    pub(super) miniatures: Rc<RefCell<Miniatures<gdk::MemoryTexture>>>,
    /// The pages whose rows asked and have not been answered, which every batch asks about until
    /// one is.
    pub(super) wanted_pages: BTreeSet<usize>,
    /// §12.3.6's previews the worker has answered, by key, beside the window for
    /// [`Self::miniatures`]' reason; a file that states none is held as none (ADR 5301).
    pub(super) previews: Rc<RefCell<Previews<gdk::MemoryTexture>>>,
    /// The keys whose rows asked for a preview and have not been answered, beside the window so a
    /// row GTK binds while the window is borrowed still records its ask.
    pub(super) wanted_previews: Rc<RefCell<BTreeSet<String>>>,
    /// The files panel's rows as last built, and whether they were §12.3.6's `FreeForm` scatter,
    /// which the panel is built again from when previews arrive.
    pub(super) files: Option<(Vec<PanelRow>, bool)>,
    /// *About* as it stands on the screen, and the answers it was built from: the next exchange replaces
    /// the window's [`super::heard::Heard`].
    pub(super) about: Option<(Box<super::heard::Heard>, crate::tree::Kept)>,
    /// The page area beside the notebook, which Table 158's `/Direction` `N` takes out.
    pub(super) page: Option<gtk4::Widget>,
    /// Whether the panels' last answers stated that `N`, kept because the next exchange replaces
    /// the window's `Heard` while the panels stand.
    pub(super) whole: bool,
    /// Where the question of the panel the document opens on stands (ADR 5317).
    pub(super) opening: AtOpening,
    /// The reader showed or hid the panels, which no answer about the opening overrules.
    pub(super) chosen: bool,
    /// The answers the panels were last built from, kept in test builds as the state the panels
    /// show until they are built again (ADR 5381): the next exchange replaces the window's
    /// `Heard`, so a test that waited on it would be checking a moment.
    #[cfg(test)]
    pub(super) built: Option<Box<super::heard::Heard>>,
}

/// The question of which panel a document opens on — Table 29's `/PageMode` and §12.3.5's
/// collection — from the document's opening to its answer (ADR 5317).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AtOpening {
    /// No document has opened yet, or the reader's own choice made the question moot.
    #[default]
    Unasked,
    /// The document opened: asked once a page is on the screen.
    Due,
    /// Asked with the next exchange.
    Wanted,
    /// Sent, and not yet answered; a restart before the answer asks again.
    Sent,
    /// Answered, so a restart's reopening of the same file does not ask again.
    Answered,
}

impl AtOpening {
    /// Whether the batch about to go asks the question, which it then has.
    pub(super) fn send(&mut self) -> bool {
        let wanted = *self == Self::Wanted;
        if wanted {
            *self = Self::Sent;
        }
        wanted
    }
}

impl Side {
    /// The notebook, hidden, with an empty slot per panel.
    pub(super) fn new() -> Self {
        let (notebook, slots) = crate::host::panel_notebook(SHOWN);
        notebook.set_size_request(PANEL_WIDTH, -1);
        notebook.set_visible(false);
        Self {
            notebook,
            slots,
            wanted: panel::PanelsOwed::default(),
            miniatures: Rc::default(),
            wanted_pages: BTreeSet::new(),
            previews: Rc::default(),
            wanted_previews: Rc::default(),
            files: None,
            about: None,
            page: None,
            whole: false,
            opening: AtOpening::Unasked,
            chosen: false,
            #[cfg(test)]
            built: None,
        }
    }

    /// The notebook beside `page`, in a box that takes the page's place.
    pub(super) fn beside(&mut self, page: &impl IsA<gtk4::Widget>) -> gtk4::Box {
        self.page = Some(page.clone().upcast());
        let beside = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        beside.append(&self.notebook);
        beside.append(page);
        beside
    }

    /// Shows the notebook or hides it, and gives the page what is left: Table 158's `/Direction`
    /// `N` takes the page out only while the files are on the screen, because a window of neither
    /// shows nothing at all (ADR 9772).
    fn show_panels(&self, shown: bool) {
        self.notebook.set_visible(shown);
        self.notebook.set_hexpand(self.whole);
        if let Some(page) = self.page.as_ref() {
            page.set_visible(!(self.whole && shown));
        }
    }
}

impl ConfinedWindow {
    /// The panel's key (`viewer_host::WindowAct::Panel`, `o`): shown, its answers asked for with
    /// the next exchange; hidden, nothing asked.
    pub(super) fn toggle_panels(&mut self) {
        self.side.chosen = true;
        let shown = !self.side.notebook.is_visible();
        self.side.show_panels(shown);
        if shown {
            self.want_panels();
        }
    }

    /// The panels shown, turned to `tab` (`viewer_host::WindowAct::ShowPanel`).
    pub(super) fn show_the_panel(&mut self, tab: Tab) {
        self.side.chosen = true;
        self.side.show_panels(true);
        self.side
            .notebook
            .set_current_page(Some(crate::host::notebook_page(tab)));
        self.want_panels();
    }

    /// `Event::Opened`: the panel the document opens on is due, to be asked once a page is on the
    /// screen. `afresh` where another file replaced the one this tab showed (ADR 5190), which
    /// opens on its own panel; a restart's reopening of the same file asks nothing again.
    pub(super) fn opening_is_due(&mut self, afresh: bool) {
        if afresh {
            self.side.opening = AtOpening::Unasked;
            self.side.chosen = false;
            self.side.whole = false;
            self.side.show_panels(self.side.notebook.get_visible());
        }
        if self.side.opening != AtOpening::Answered && !self.side.chosen {
            self.side.opening = AtOpening::Due;
        }
    }

    /// A page is on the screen: Table 29's `/PageMode` and §12.3.5's collection go with the next
    /// exchange, where the opening left them due.
    ///
    /// **Asked after page one and not with it** (ADR 5317): the panels are asked only when shown
    /// (ADR 5189), so a document that opens on one costs one exchange for the question and one for
    /// the panels, both behind the page — `CLAUDE.md` principle 2's "nothing eager" — rather than
    /// every document's opening paying for answers most never show.
    pub(super) fn ask_the_presentation(&mut self) {
        if self.side.opening != AtOpening::Due {
            return;
        }
        self.side.opening = AtOpening::Wanted;
        self.reask = true;
        self.send_held();
    }

    /// The worker answered which panel the document opens on: shown on it, and its answers asked
    /// for, unless the reader has already shown or hidden the panels (ADR 5317).
    ///
    /// The rule is `viewer_host::panel::Tab::at_opening`'s: Table 29's `/PageMode` where it names
    /// a panel, and otherwise §12.3.5's collection unless Table 153's `/View` is `H`. Table 158's
    /// `/Direction` `N` is then [`Self::build_panels`]' when the rows arrive.
    pub(super) fn take_the_presentation(&mut self) {
        let Some(super::heard::OpensOn(opening)) = self.heard.presented() else {
            return;
        };
        self.side.opening = AtOpening::Answered;
        let at = opening.and_then(|tab| SHOWN.iter().position(|shown| *shown == tab));
        let Some(at) = at.and_then(|at| u32::try_from(at).ok()) else {
            return;
        };
        if self.side.chosen {
            return;
        }
        self.side.show_panels(true);
        self.side.notebook.set_current_page(Some(at));
        self.want_panels();
    }

    /// Asks for every panel's answers with the next exchange.
    pub(super) fn want_panels(&mut self) {
        self.side.wanted.owe_every();
        self.reask = true;
        self.send_held();
    }

    /// The list a panel was built from has moved: asked again, as the in-process window builds its
    /// files and layers tabs again. Hidden panels ask for everything when they are shown.
    pub(super) fn a_panel_moved(&mut self, tab: Tab) {
        if self.side.notebook.is_visible() {
            self.want_the_panel(tab);
        }
    }

    /// The pages are in another order, or are others: every list names pages by where they stood.
    pub(super) fn the_pages_moved(&mut self) {
        if self.side.notebook.is_visible() {
            for tab in SHOWN {
                self.side.wanted.owe(*tab);
            }
            self.reask = true;
            self.send_held();
        }
    }

    /// Asks for one panel's answers with the next exchange, where the answer it shows has moved
    /// and the others' have not.
    pub(super) fn want_the_panel(&mut self, tab: Tab) {
        self.side.wanted.owe(tab);
        self.reask = true;
        self.send_held();
    }

    /// Builds the panels whose answers the last exchange carried, and no other, so that a page
    /// turn that moves the files list leaves the outline scrolled and opened as the reader left it.
    ///
    /// A page list built afresh forgets the rows held before, and a files list its previews, which
    /// are kept by file name while two pages may each carry a file of one name.
    pub(super) fn build_panels(&mut self) {
        let asked = self.heard.panels_carried().to_vec();
        if asked.is_empty() {
            return;
        }
        let act = self.row_sink();
        // Only §7.11.4's files have pictures; the four panels of rows ask for none.
        let pictures: crate::tree::Previews = Rc::new(|_| crate::tree::Preview::Drawn(None));
        let count = self.at.as_ref().map_or(0, |(_, _, of)| *of);
        if asked.contains(&Tab::Pages) {
            self.side.miniatures.borrow_mut().clear();
            self.side.wanted_pages.clear();
        }
        if asked.contains(&Tab::Files) {
            self.side.previews.borrow_mut().clear();
            self.side.wanted_previews.borrow_mut().clear();
            self.dedicate_to_the_collection();
        }
        let (row, show, leave) = (self.page_sink(), self.show_page_sink(), self.leave_sink());
        for (tab, slot) in SHOWN.iter().zip(&self.side.slots) {
            if !asked.contains(tab) {
                continue;
            }
            // *About* stays as the person opened and scrolled it when only what it says moved.
            let about =
                (*tab == Tab::Document).then(|| panel::rows(*tab, &self.heard).unwrap_or_default());
            if let (Some(rows), Some((heard, kept))) = (&about, &mut self.side.about)
                && kept.follow(rows)
            {
                **heard = self.heard.clone();
                continue;
            }
            while let Some(child) = slot.first_child() {
                slot.remove(&child);
            }
            let dim = |nothing| crate::host::dim_the_empty(&self.side.notebook, slot, nothing);
            if *tab == Tab::Pages {
                dim(tab.nothing().filter(|_| count == 0));
                // Appended here rather than on the idle queue, which the in-process window needs
                // because its rows read its viewer under its borrow: a row bound now is answered
                // `Busy` and asked again by the list itself.
                slot.append(&a_list_of(count, &row, &show, &leave));
                continue;
            }
            if *tab == Tab::Files {
                let scattered = self.heard.collection().is_some_and(|collection| {
                    panel::presentation(collection) == panel::Mode::FreeForm
                });
                let rows = self.heard.file_rows().unwrap_or_default();
                dim(panel::why_empty(*tab, &rows));
                self.side.files = Some((rows, scattered));
                self.show_the_files();
                continue;
            }
            let rows = panel::rows(*tab, &self.heard).unwrap_or_default();
            dim(panel::why_empty(*tab, &rows));
            let switches = crate::tree::Switches::default();
            let (widget, kept) = crate::tree::tree(&rows, &act, &pictures, &switches, &leave);
            slot.append(&widget);
            if *tab == Tab::Document {
                self.side.about = Some((Box::new(self.heard.clone()), kept));
            }
        }
        #[cfg(test)]
        {
            self.side.built = Some(Box::new(self.heard.clone()));
        }
    }

    /// What Enter in a list ends in: the keyboard back on the page (ADR 10758 point 5).
    fn leave_sink(&self) -> Rc<dyn Fn()> {
        let area = self.area.downgrade();
        Rc::new(move || {
            if let Some(area) = area.upgrade() {
                area.grab_focus();
            }
        })
    }

    /// Puts the files panel's rows in its slot: §12.3.6's `FreeForm` on a surface with places on
    /// it, as the in-process window draws it (ADR 1251), and every other arrangement as a tree.
    fn show_the_files(&self) {
        let (Some((rows, scattered)), Some(slot)) = (
            self.side.files.as_ref(),
            SHOWN
                .iter()
                .position(|tab| *tab == Tab::Files)
                .and_then(|at| self.side.slots.get(at)),
        ) else {
            return;
        };
        while let Some(child) = slot.first_child() {
            slot.remove(&child);
        }
        let (act, pictures) = (self.row_sink(), self.preview_sink());
        let leave = self.leave_sink();
        if *scattered {
            slot.append(&crate::tree::scatter(rows, &act, &pictures));
        } else {
            let switches = crate::tree::Switches::default();
            slot.append(&crate::tree::tree(rows, &act, &pictures, &switches, &leave).0);
        }
    }

    /// Table 158's `/Direction` `N`, obeyed as the in-process window obeys it: the page area
    /// taken out while the panels are shown, and put back for a document that does not ask.
    ///
    /// §12.3.5.1, Table 158:
    ///
    /// > N indicates that the window is not split. The entire window region shall be dedicated to
    /// > the file navigation view.
    fn dedicate_to_the_collection(&mut self) {
        self.side.whole = self.heard.collection().is_some_and(panel::whole_window);
        self.side.show_panels(self.side.notebook.get_visible());
    }

    /// §12.3.6's preview of one file, where the worker has answered for it, and otherwise the
    /// file's icon with its key asked about in the next exchange (ADR 5301).
    ///
    /// [`Self::page_sink`]'s shape, without its retry: a tree row has none, so the rows are built
    /// again by [`Self::hold_the_previews`] once the answer is in.
    pub(super) fn preview_sink(&self) -> crate::tree::Previews {
        let me = self.me.clone();
        let held = Rc::clone(&self.side.previews);
        let wanted = Rc::clone(&self.side.wanted_previews);
        Rc::new(move |name: &str| {
            if let Some(picture) = held.borrow().get(name) {
                return crate::tree::Preview::Drawn(picture.clone());
            }
            if wanted.borrow_mut().insert(name.to_owned()) {
                // From the idle queue, because GTK binds a row inside whatever laid the list out,
                // which is a command holding the window.
                let me = me.clone();
                gtk4::glib::idle_add_local_once(move || {
                    if let Some(this) = me.upgrade()
                        && let Ok(mut this) = this.try_borrow_mut()
                        && !this.side.wanted_previews.borrow().is_empty()
                    {
                        this.reask = true;
                        this.send_held();
                    }
                });
            }
            crate::tree::Preview::Drawn(None)
        })
    }

    /// Holds the previews this exchange answered and builds the files panel again from the rows
    /// it showed, so a row asked once is drawn with its picture.
    pub(super) fn hold_the_previews(&mut self) {
        let mut answered = false;
        for (name, image) in self.heard.previews() {
            self.side.wanted_previews.borrow_mut().remove(name);
            let _ = self.side.previews.borrow_mut().picture(name, || {
                image.and_then(|image| {
                    crate::page::thumbnail(image)
                        .inspect_err(|error| {
                            viewer_host::say!("note: cannot show {name:?}'s preview: {error}");
                        })
                        .ok()
                })
            });
            answered = true;
        }
        if answered {
            self.show_the_files();
        }
    }

    /// Holds the rows this exchange answered, which the list's next ask for each draws.
    pub(super) fn hold_the_miniatures(&mut self) {
        let answered: Vec<usize> = self.heard.miniature_pages().collect();
        for page in answered {
            self.side.wanted_pages.remove(&page);
            let entry = viewer_host::page_entry(&self.heard, page);
            let picture = entry.thumbnail.as_ref().and_then(|image| {
                crate::page::thumbnail(image)
                    .inspect_err(|error| {
                        viewer_host::say!(
                            "note: the small picture of page {page} cannot be \
                             shown: {error}"
                        );
                    })
                    .ok()
            });
            let _ = self.side.miniatures.borrow_mut().row(page, || Held {
                label: entry.label,
                picture,
            });
        }
    }

    /// §12.3.4: one page's label and miniature where the worker has answered for it, and
    /// otherwise `Busy` with the page asked for in the next exchange.
    pub(super) fn page_sink(&self) -> Rc<dyn Fn(usize) -> pages::Answer> {
        let me = self.me.clone();
        let held = Rc::clone(&self.side.miniatures);
        Rc::new(move |index| {
            let Some(this) = me.upgrade() else {
                return pages::Answer::Gone;
            };
            if let Some(row) = held.borrow().shared(index) {
                return pages::Answer::Row(row);
            }
            // A window held by the command that laid the list out asks on the row's next try.
            if let Ok(mut this) = this.try_borrow_mut()
                && this.side.wanted_pages.insert(index)
            {
                this.reask = true;
                this.send_held();
            }
            pages::Answer::Busy
        })
    }

    /// §12.3.4: "allowing the user to navigate to a page by clicking its thumbnail image", as the
    /// in-process window's list does.
    pub(super) fn show_page_sink(&self) -> Rc<dyn Fn(usize)> {
        let me = self.me.clone();
        Rc::new(move |index| {
            let Some(this) = me.upgrade() else {
                return;
            };
            if let Ok(mut this) = this.try_borrow_mut() {
                this.dispatch(Command::GoTo(PageTarget::Index(index)));
            }
        })
    }

    /// What a press on a row sends: §12.3.3's item's destination or action and §8.11.4.3's group
    /// turned, as the in-process window's rows send them; a turned group asks for the layers
    /// again, since its own row's state is part of the answer.
    pub(super) fn row_sink(&self) -> Rc<dyn Fn(&RowAction)> {
        let me = self.me.clone();
        Rc::new(move |action| {
            let Some(this) = me.upgrade() else {
                return;
            };
            let mut this = this.borrow_mut();
            match action.clone() {
                RowAction::Activate(object) => this.dispatch(Command::Activate(object)),
                RowAction::Toggle { group, on, .. } => {
                    this.dispatch(Command::SetGroup { group, on });
                    this.want_the_panel(Tab::Layers);
                }
                // §7.11.4's bytes come back as `Event::Extracted`, which `extracted` writes.
                RowAction::Extract { name } => this.dispatch(Command::Extract { name }),
                ref said @ (RowAction::Say { .. } | RowAction::TakeOutKnown(_)) => {
                    if let Some(command) = viewer_host::about::command(said) {
                        this.dispatch(command);
                    }
                }
                RowAction::SaveKnown => {
                    // The answers the list was built from, since an exchange after them carries none.
                    let said = this.side.about.as_ref().map(|(about, _)| {
                        viewer_host::about::saved_beside(about.as_ref(), this.file.path())
                    });
                    if let Some(said) = said {
                        this.say(&said);
                    }
                }
                // This window's list has no lines of *What I Changed*, and the tree opens the line to type
                // in, whose Enter is a `Say`.
                RowAction::ShowChange(_)
                | RowAction::BackTo(_)
                | RowAction::TakeOut(_)
                | RowAction::CopyChanges
                | RowAction::Type { .. }
                | RowAction::Inert => {}
            }
        })
    }
}

/// A list of `count` pages that keeps its own choice.
fn a_list_of(
    count: usize,
    row: &Rc<dyn Fn(usize) -> pages::Answer>,
    show: &Rc<dyn Fn(usize)>,
    leave: &Rc<dyn Fn()>,
) -> gtk4::Widget {
    let choice = Rc::new(RefCell::new(PageChoice::default()));
    choice.borrow_mut().of(count, 0);
    let list = Rc::new(RefCell::new(None::<Rc<pages::PageList>>));
    let (chosen, shown) = (Rc::clone(&choice), Rc::clone(&list));
    let (show, leave) = (Rc::clone(show), Rc::clone(leave));
    let acts: pages::Acts = Rc::new(move |act| {
        let Ok(mut choice) = chosen.try_borrow_mut() else {
            return true;
        };
        let came = match act {
            pages::Act::Press(page, held) | pages::Act::PressTwice(page, held) => {
                choice.press(page, modifiers(held))
            }
            pages::Act::Release(dragged) => choice.release(dragged),
            pages::Act::Key(key, held, rows) => {
                key_pressed(key).map_or(Came::NotHere, |key| choice.key(key, modifiers(held), rows))
            }
            pages::Act::Round(_)
            | pages::Act::Seen
            | pages::Act::Moved
            | pages::Act::Size(_)
            | pages::Act::Step(_)
            | pages::Act::Drag(_) => Came::Here,
        };
        if let Some(list) = shown.borrow().as_ref() {
            list.show(&choice);
        }
        match came {
            Came::Show(page) => show(page),
            Came::Read(page) => {
                show(page);
                leave();
            }
            Came::Leave => leave(),
            // This window changes no page.
            Came::Here | Came::NotHere | Came::Do(_) => {}
        }
        came != Came::NotHere
    });
    let made = pages::PageList::new(row, &acts);
    made.fill(&choice.borrow(), true);
    let widget = made.widget().clone().upcast();
    *list.borrow_mut() = Some(made);
    widget
}
