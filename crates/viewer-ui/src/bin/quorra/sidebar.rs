//! The panel this program draws for itself, and where the pointer is with respect to it.
//!
//! `viewer_ui::chrome` knows how to draw a sidebar and a modal card; what is here is everything
//! that decides *what* it draws and *what a click on it means* — which is a host's, because the
//! three lists come from three queries and the fourth thing on the screen is `/NOTICE`. The
//! pointer lives here too: whether it is over the panel or over the page is the first question
//! every gesture asks, and answering it twice in two modules is how the two would come apart.

use viewer_core::{Answer, Command, Layer, PageTarget, PointerAction, Query};
use viewer_host::{RowAction, ZoomTravel};
use viewer_ui::chrome::{Content, Hit, PagesKept, Step};
use viewer_ui::winit_input::wheel_travel;

use crate::app::{App, at};
use crate::typing::Typing;

use viewer_host::tools::Aim;

/// How far the wheel is turned with Ctrl, in logical pixels, until the pages of the grid are twice as large.
const WHEEL_DOUBLES: f32 = 240.0;

impl App {
    /// The panel's own display list for this frame, or `None` when there is nothing to draw.
    ///
    /// Rebuilt per frame rather than kept: it is a few hundred glyph fills against the page's
    /// tens of thousands, and a cache would be one more thing that can disagree with the scroll
    /// position.
    pub(crate) fn panel_list(&self) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        if !self.panel.shown {
            return None;
        }
        let (height, scale) = self.panel_extent()?;
        let layers = self.layers();
        let mut panel = self
            .panel
            .draw(chrome, self.content(&layers), height, scale);
        if self.comments_are_seen() {
            self.draw_the_comments(&mut panel, height, scale);
            // A tall row scrolled half away reaches over the strip.
            self.panel
                .draw_the_tabs(&mut panel, chrome, self.content(&layers), scale);
        }
        if self.finds_are_seen() {
            self.draw_the_finds(&mut panel, height, scale);
        }
        Some(viewer_ui::chrome::moved_down(panel, self.panel_top()))
    }

    /// The About card's display list for this frame, or `None` when it is not shown.
    pub(crate) fn about_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        if !self.about.shown {
            return None;
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        Some(
            self.about
                .draw(chrome, self.on_the_card(), width, height, scale),
        )
    }

    /// §7.6.4.1's card, where the document has asked for a password.
    ///
    /// Beside the notices card rather than in a module of its own for the reason the notices card
    /// is here: both are modal chrome this host draws over the page, and both are one call into
    /// `viewer_ui::chrome`.
    pub(crate) fn password_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.password.draw(chrome, width, height, scale)
    }

    /// `CLAUDE.md`'s question, where the *ask* level has one outstanding.
    ///
    /// Beside the password card for the reason that one is beside the notices card: all three are
    /// modal chrome this host draws over the page, and each is one call into `viewer_ui::chrome`.
    pub(crate) fn question_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.question.draw(chrome, width, height, scale)
    }

    /// The settings, where a person has put their card up.
    pub(crate) fn menu_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.menu.draw(chrome, (width, height, scale))
    }

    /// Why there is no document at all, where there is none.
    ///
    /// Beside the password card for the same reason it is: both are chrome this host draws over a
    /// window with no page in it, and `App::without_a_page` is the path that gets either of
    /// them onto the screen (ADR 0545).
    pub(crate) fn refusal_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.refused.draw(chrome, width, height, scale)
    }

    /// §8.11.4.3's `/Order`, asked for fresh.
    ///
    /// Unlike the outline and the attachments this is *not* cached: a click on a layer's switch
    /// changes it, so a copy taken when the document opened would be the one thing on the panel
    /// that lies.
    pub(crate) fn layers(&self) -> Vec<Layer> {
        match self.viewer.query(Query::Layers) {
            Answer::Layers(layers) => layers,
            _ => Vec::new(),
        }
    }

    /// Why the outline's list is empty, as the panel judges it.
    #[cfg(test)]
    pub(crate) fn why_no_contents(&self) -> Option<&'static str> {
        self.panel
            .why_empty(viewer_host::Tab::Contents, self.content(&[]))
    }

    /// The three lists, gathered for one call into the sidebar.
    pub(crate) fn content<'a>(&'a self, layers: &'a [Layer]) -> Content<'a> {
        Content {
            outline: &self.outline,
            layers,
            attachments: &self.attachments,
            external_files: &self.external_files,
            articles: &self.articles,
            collection: self
                .collection
                .as_ref()
                .map(
                    |(collection, initial, order)| viewer_ui::chrome::Presentation {
                        collection,
                        initial,
                        order,
                        previews: &self.previews,
                    },
                ),
            information: &self.information,
            metadata: self.metadata.as_ref(),
            page_count: self.page_count,
            pages: Some(&self.pages),
            changes: &self.changes.rows,
            steps: Some(&self.steps),
            choice: Some(PagesKept {
                chosen: &self.choice,
                pictures: &self.page_pictures,
            }),
        }
    }

    /// Fetches §12.3.4's rows the panel is about to draw, and no others.
    ///
    /// Called from `present`, which is the one place that runs before the panel is drawn and holds
    /// `&mut self`.
    ///
    /// **This used to build every row of the list the first time the tab was shown**, which is
    /// `CLAUDE.md` section 2's forbidden thumbnail generation reached by a different road: a
    /// document stating Table 29's `/PageMode /UseThumbs` opens that tab as it opens, so the whole
    /// list was on the *launch path* — measured at **121 ms of a 156 ms first present** on a
    /// thousand-page document, by the trace line below, which is why the line is there. The two
    /// native hosts never had it, because a `GtkListView` and a `QAbstractListModel` bind the rows
    /// they lay out and this host lays out its own.
    ///
    /// A document with no thumbnails at all still gets rows — the rows are its pages, and
    /// §12.3.4's NOTE is why a page without one is still a page.
    pub(crate) fn fill_visible_pages(&mut self) {
        // What is chosen in a list that was put away is chosen no more for what is done to pages.
        self.choice.seen(self.panel.shows_pages());
        if !self.panel.shows_pages() {
            self.page_pictures.leave();
            return;
        }
        let Answer::Count(count) = self.viewer.query(Query::PageCount) else {
            return;
        };
        self.page_count = count;
        let Some((height, scale)) = self.panel_extent() else {
            return;
        };
        let wanted = self.panel.visible_pages(count, height, scale);
        self.mind_the_pages(height, scale);
        let began = std::time::Instant::now();
        let mut fetched = 0_usize;
        for index in wanted.clone() {
            if self.pages.get(index).is_some() {
                continue;
            }
            let entry = viewer_host::page_entry(&self.viewer, index);
            fetched = fetched.saturating_add(1);
            drop(self.pages.row(index, || viewer_host::Held {
                label: entry.label,
                picture: entry.thumbnail,
            }));
        }
        if fetched > 0 {
            self.trace.say(
                crate::trace::Topic::Panel,
                format_args!(
                    "§12.3.4: rows {}..{} of {count} on the screen, {fetched} fetched in {:?}, \
                     {} held",
                    wanted.start,
                    wanted.end,
                    began.elapsed(),
                    self.pages.len()
                ),
            );
        }
    }

    /// The rows of *What I Changed*, told again where the panel shows them and they are not the ones
    /// it has. Beside [`Self::fill_visible_pages`] and for its reason: while the panel is shut, or shows
    /// another of its lists, an edit costs a comparison and nothing is built (ADR 11280).
    pub(crate) fn fill_the_changes(&mut self) {
        if !self.panel.shows_the_changes() {
            return;
        }
        let document = self.documents.focused();
        let of = (document, self.viewer.past_count(document));
        if self.changes.of == Some(of) {
            return;
        }
        let layers = self.layers();
        let line = self.panel.line(self.content(&layers));
        self.changes = Changes {
            of: Some(of),
            rows: if of.1 == 0 {
                Vec::new()
            } else {
                viewer_host::past::rows(&viewer_host::past::lines(&self.viewer, document))
            },
        };
        let (height, scale) = self.panel_extent().unwrap_or((0, 1.0));
        let mut panel = std::mem::take(&mut self.panel);
        panel.follow_the_line(line, self.content(&layers), height, scale);
        self.panel = panel;
    }

    /// The small pictures beside the lines of *What I Changed* that are in sight, brought up to the list
    /// before a frame is drawn.
    pub(crate) fn mind_the_steps(&mut self) {
        if let Some((height, scale)) = self.panel_extent() {
            self.mind_the_steps_in(height, scale);
        }
    }

    /// The same for a panel `height` pixels high, on a screen of `scale` pixels to a logical one.
    pub(crate) fn mind_the_steps_in(&mut self, height: u32, scale: f32) {
        if !self.panel.shows_the_changes() || self.changes.rows.is_empty() || self.lists_due {
            self.steps.leave();
            return;
        }
        let in_sight = self.panel.steps_in_sight(self.content(&[]), height, scale);
        let busy = self.turning.is_some() || self.viewer.awaits_a_read();
        let document = self.documents.focused();
        self.steps_moved |= self
            .steps
            .attend(&mut self.viewer, document, in_sight, scale, busy);
    }

    /// Has every file of the document looked for while the list of files is in sight, as
    /// `NativeWindow::look_for_every_file` has it for the other windows (ADR 11687).
    pub(crate) fn look_for_every_file(&mut self) {
        if !self.panel.shows_files() {
            return;
        }
        if let viewer_seat::Seat::Here(viewer) = &mut self.viewer {
            viewer.look_at_every_file();
            self.prepare_what_waits();
        }
    }

    /// Whether a picture is waited for, and when it is looked for again.
    pub(crate) fn look_at_the_steps(&mut self) -> Option<std::time::Instant> {
        if !self.steps.wants_a_look() {
            return None;
        }
        let now = std::time::Instant::now();
        if self.steps_due.is_none_or(|due| due <= now) {
            self.mind_the_steps();
            if std::mem::take(&mut self.steps_moved) {
                self.redraw();
            }
            self.steps_due = self
                .steps
                .wants_a_look()
                .then(|| now.checked_add(viewer_host::step_pictures::LOOK))
                .flatten();
        }
        self.steps_due
    }

    /// What the document says of itself, read again after an edit of it or once another document is in
    /// front: the rows, the tab's name and the title bar follow (ADR 11314). A comparison on every
    /// other frame.
    pub(crate) fn follow_what_is_said(&mut self) {
        let document = self.documents.focused();
        let of = (document, self.viewer.information_count(document));
        if self.lists_due || self.said_of == Some(of) {
            return;
        }
        let another = self.said_of.is_none_or(|(before, _)| before != document);
        self.said_of = Some(of);
        self.panel.known_changed();
        if another {
            self.panel.say_nothing();
        }
        if !another || of.1 > 0 {
            self.take_what_is_said();
            self.retitle();
        }
    }

    /// Offers the largest line of the first page as the title, where *About* is looked at and the
    /// document needs one.
    pub(crate) fn offer_the_title(&mut self) {
        if self.lists_due || !self.panel.shows_the_changes() {
            return;
        }
        let line = viewer_host::about::title_offered(
            &self.viewer,
            &self.information,
            self.metadata.as_ref(),
        );
        self.panel.offer_the_title(line);
    }

    /// Says of the document what a row of *About* says.
    fn say_of_it(&mut self, said: &RowAction) {
        if let Some(command) = viewer_host::about::command(said) {
            self.dispatch(command);
        }
    }

    /// Ends the typing into a line of *About*, saying what was typed, or what stands in it where Enter
    /// ended it.
    pub(crate) fn leave_the_line(&mut self, entered: bool) {
        if let Some(said) = self.panel.say_it(entered) {
            self.say_of_it(&said);
        }
    }

    /// A key while a line of *About* is typed into, which takes all of them: whether one is.
    pub(crate) fn about_key(&mut self, key: &winit::keyboard::Key<&str>) -> bool {
        use winit::keyboard::{Key, NamedKey};

        if !self.panel.is_typed_into() {
            return false;
        }
        match key {
            Key::Named(NamedKey::Enter) => self.leave_the_line(true),
            Key::Named(NamedKey::Tab) => self.leave_the_line(false),
            Key::Named(NamedKey::Escape) => self.panel.say_nothing(),
            Key::Named(NamedKey::Backspace | NamedKey::Delete) => self.panel.rub_out(),
            Key::Named(NamedKey::Space) => self.panel.typed(" "),
            Key::Named(
                NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::Home | NamedKey::End,
            ) => {
                self.panel.mark_all(false);
            }
            Key::Character(text) if self.control && !self.alt => {
                if text.eq_ignore_ascii_case("a") {
                    self.panel.mark_all(true);
                } else if text.eq_ignore_ascii_case("v") {
                    // One line, whatever was copied.
                    let line = self
                        .clipboard
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    self.panel.typed(&line);
                }
            }
            Key::Character(text) if !text.is_empty() => self.panel.typed(text),
            _ => {}
        }
        self.redraw();
        true
    }

    /// The *What I Changed* of the *Edit* menu: the panel at that list, with the keyboard on its newest
    /// line (ADR 11280).
    pub(crate) fn show_the_changes(&mut self) {
        self.panel.show(viewer_host::Tab::Document);
        self.fill_the_changes();
        // Its row stands above the list, whose newest line the keyboard is put on by its place.
        self.offer_the_title();
        let (height, scale) = self.panel_extent().unwrap_or((0, 1.0));
        let layers = self.layers();
        let mut panel = std::mem::take(&mut self.panel);
        panel.enter_the_changes(self.content(&layers), height, scale);
        self.panel = panel;
        self.resize_page();
    }

    /// The list of what was changed, on the clipboard for whoever has to say what was.
    fn copy_the_changes(&mut self) {
        let text = viewer_host::past::written_out(&self.viewer, self.documents.focused());
        viewer_host::tell!("{}", viewer_host::past::copied(&text));
        if text.is_empty() {
            return;
        }
        if let Err(error) = self.platform_clipboard.put(&text) {
            viewer_host::tell!("note: {error}, so the copy stayed inside this program");
        }
        self.clipboard = text;
    }

    /// The panel's list in words, while the keyboard is in it and it is not the document's own.
    pub(crate) fn panel_aloud(&self) -> Option<viewer_accessibility::Asked> {
        if self.comments_are_seen() && self.panel.has_the_keyboard() {
            return Some(self.comments_pane.aloud(&self.comments, &self.viewer));
        }
        if self.finds_are_seen() && self.panel.has_the_keyboard() {
            return Some(self.finds_pane.aloud(&self.finds, &self.viewer));
        }
        let mut asked = self.panel.aloud(self.content(&[]))?;
        // What the line above the page says came of a key in this list as often as not.
        if let Some(line) = self.the_line() {
            let said = line.rows.iter().map(|row| row.sentence.clone());
            asked
                .parts
                .splice(0..0, said.map(viewer_accessibility::Part::Words));
        }
        Some(asked)
    }

    /// §12.3.6's preview pictures for the rows the files panel is about to draw, and Table 158's
    /// `/Direction` `N`.
    ///
    /// Beside `fill_visible_pages` and for its reason: a preview is an embedded document opened
    /// and a page's §12.3.4 `/Thumb` decoded, so the panel fetches the rows it is showing and no
    /// others. Three of Table 160's layouts are made of those pictures and the other four are not,
    /// which is why nothing is fetched for a collection presented as a tree, a details view or a
    /// tile view (ADR 1251).
    ///
    /// The window's own region is given to the panel where Table 158 asks for it — "\[t]he entire
    /// window region shall be dedicated to the file navigation view" — and taken back the moment
    /// the document states something else, so nothing survives a second document (ADR 1252).
    pub(crate) fn fill_collection_previews(&mut self) {
        let Some((height, scale)) = self.panel_extent() else {
            return;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width in pixels, which is thousands"
        )]
        let logical = |pixels: u32| pixels as f32 / scale.max(0.01);
        let dedicated = self
            .collection
            .as_ref()
            .is_some_and(|(collection, _, _)| viewer_host::panel::whole_window(collection));
        self.panel.dedicate(match (dedicated, self.window()) {
            (true, Some((width, _, _))) => Some(logical(width)),
            _ => None,
        });
        self.look_for_every_file();
        if !self.panel.shows_files() {
            return;
        }
        let wanted: Vec<String> = match self.collection.as_ref() {
            Some((collection, initial, order)) => {
                let rows = viewer_host::panel::collection_rows(
                    collection,
                    initial,
                    order,
                    &self.attachments,
                );
                let mut keys = Vec::new();
                preview_keys(&rows, &mut keys);
                keys
            }
            None => return,
        };
        let shown = self.panel.visible_previews(wanted.len(), height, scale);
        // Disjoint field borrows: the picture is fetched through the viewer while the cache is
        // being filled, and only naming the two fields apart makes that one statement.
        let viewer = &self.viewer;
        let previews = &mut self.previews;
        for name in wanted.get(shown).unwrap_or_default() {
            // One not heard of yet is held as nothing, so it is asked about at the next refresh.
            let _ = previews.picture_heard(name, || {
                viewer_host::panel::attachment_preview(viewer, name)
            });
        }
    }

    /// What the pointer moving does: the panel's highlight, or the page's §12.5.5 appearance.
    ///
    /// Only one of the two, and never both: a hover highlight in the panel and a rollover
    /// appearance on the page are both answers to "what is under the pointer", and answering
    /// both would leave an annotation lit up behind a panel.
    pub(crate) fn pointer_moved(&mut self) {
        if self.arranging_dragged() || self.about.shown {
            return;
        }
        if self.drag_in_the_pages() {
            return;
        }
        if self.hover_the_comments() || self.hover_the_finds() {
            self.redraw();
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let layers = self.layers();
        // The struct is written out here rather than built by `content`: `self.panel` is
        // borrowed mutably, and only a *field* borrow of the other three is disjoint from it.
        let moved = self.panel.hover(
            self.in_the_panel(),
            Content {
                outline: &self.outline,
                layers: &layers,
                attachments: &self.attachments,
                external_files: &self.external_files,
                articles: &self.articles,
                collection: self
                    .collection
                    .as_ref()
                    .map(
                        |(collection, initial, order)| viewer_ui::chrome::Presentation {
                            collection,
                            initial,
                            order,
                            previews: &self.previews,
                        },
                    ),
                information: &self.information,
                metadata: self.metadata.as_ref(),
                page_count: self.page_count,
                pages: Some(&self.pages),
                changes: &self.changes.rows,
                steps: Some(&self.steps),
                choice: Some(PagesKept {
                    chosen: &self.choice,
                    pictures: &self.page_pictures,
                }),
            },
            scale,
        );
        drop(layers);
        if moved {
            self.redraw();
        }
        if self.over_panel() {
            if let Some(state) = self.state.as_ref() {
                state.window.set_cursor(winit::window::CursorIcon::Default);
            }
            return;
        }
        let point = self.on_page(self.cursor);
        // **A drag that began inside a field belongs to that field's value**, and the page's own
        // selection is not asked to extend: two highlights over one gesture would say the person
        // had swept the page as well. The anchor stays where the press put it and the caret
        // follows the pointer, which is what makes the pair a selection — `Query::Offset` is asked
        // with the field's point and the pointer's, because a drag that leaves the widget's
        // rectangle is still a drag inside its value (ADR 0225).
        if self.dragging
            && let Some(typing) = self.typing
        {
            // A password field whose characters are not known here is one selection (ADR 9520).
            if self.password_is_unread() {
                return;
            }
            if let Some(at) = self.typing_at(typing)
                && let Answer::Offset(offset) = self.viewer.query(Query::Offset { at, point })
                && offset != typing.caret
            {
                self.typing = Some(Typing {
                    caret: offset,
                    ..typing
                });
                self.redraw();
            }
            return;
        }
        self.dispatch(Command::Pointer {
            at: point,
            action: if self.dragging {
                PointerAction::Dragged
            } else {
                PointerAction::Moved
            },
        });
        // §12.5.6.5's activation region or the page's text, asked at pointer speed — which is
        // why each is a query rather than a command with an event coming back (ADR 2856).
        if let Some(state) = self.state.as_ref() {
            state.window.set_cursor(match self.aim() {
                // A tool in the hand has the press, whatever is under it.
                Aim::Point => winit::window::CursorIcon::Crosshair,
                Aim::Thing => winit::window::CursorIcon::Grab,
                Aim::Nothing => match viewer_host::Under::at(&self.viewer, point) {
                    viewer_host::Under::Link => winit::window::CursorIcon::Pointer,
                    viewer_host::Under::Text => winit::window::CursorIcon::Text,
                    viewer_host::Under::Nothing => winit::window::CursorIcon::Default,
                },
            });
        }
    }

    /// What a click inside the panel does.
    pub(crate) fn click_panel(&mut self) {
        if self.press_the_edge()
            || self.press_the_comments()
            || self.press_the_finds()
            || self.press_the_pages()
        {
            return;
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        // The outline and the attachments are fields rather than queries for exactly this:
        // `Sidebar::click` produces a command for the viewer, and an `Answer` borrowing it would
        // still be alive. The layers are queried and the answer is *owned*, so the borrow ends
        // before the command goes out.
        let layers = self.layers();
        let hit = self.panel.click(
            self.in_the_panel(),
            Content {
                outline: &self.outline,
                layers: &layers,
                attachments: &self.attachments,
                external_files: &self.external_files,
                articles: &self.articles,
                collection: self
                    .collection
                    .as_ref()
                    .map(
                        |(collection, initial, order)| viewer_ui::chrome::Presentation {
                            collection,
                            initial,
                            order,
                            previews: &self.previews,
                        },
                    ),
                information: &self.information,
                metadata: self.metadata.as_ref(),
                page_count: self.page_count,
                pages: Some(&self.pages),
                changes: &self.changes.rows,
                steps: Some(&self.steps),
                choice: Some(PagesKept {
                    chosen: &self.choice,
                    pictures: &self.page_pictures,
                }),
            },
            scale,
        );
        drop(layers);
        self.act_in_the_panel(hit);
    }

    /// Does what a click or a key in the panel asked for.
    fn act_in_the_panel(&mut self, hit: Option<Hit>) {
        // The lists are still those of the document left, whose objects, pages and files are not
        // this one's (`viewer_host::native_window::PANELS_BEHIND`, ADR 9767).
        if self.lists_due
            && matches!(
                hit,
                Some(
                    Hit::Activate(_)
                        | Hit::Extract(_)
                        | Hit::SetGroup { .. }
                        | Hit::GoTo(_)
                        | Hit::Change(_)
                )
            )
        {
            viewer_host::tell!("note: {}", viewer_host::native_window::PANELS_BEHIND);
            return;
        }
        match hit {
            Some(Hit::Activate(object)) => self.dispatch(Command::Activate(object)),
            Some(Hit::Extract(name)) => self.dispatch(Command::Extract { name }),
            // §8.11.2.2: switching a group re-decides what the page draws, so this goes to the
            // core and comes back as a render rather than as a repaint of the panel.
            // The switch is drawn as the core has it, so a click behind one of this group that waits is
            // on the switch as that one leaves it (ADR 10734).
            Some(Hit::SetGroup { group, on }) => {
                let waits =
                    self.behind_the_turn
                        .iter()
                        .rev()
                        .find_map(|waiting| match waiting.command() {
                            Some(Command::SetGroup {
                                group: before,
                                on: left,
                            }) if *before == group => Some(*left),
                            _ => None,
                        });
                let on = waits.map_or(on, |left| !left);
                self.dispatch(Command::SetGroup { group, on });
            }
            // §12.3.4: a click on a page's miniature shows that page. A page index rather than
            // a destination — the thumbnail *is* the page, so there is nothing to resolve.
            Some(Hit::GoTo(page)) => self.dispatch(Command::GoTo(PageTarget::Index(page))),
            Some(Hit::Change(action)) => match action {
                RowAction::ShowChange(at) => self.dispatch(Command::ShowChange(at)),
                RowAction::BackTo(at) => self.dispatch(Command::BackTo(at)),
                RowAction::TakeOut(at) => self.dispatch(Command::TakeOut(at)),
                RowAction::CopyChanges => self.copy_the_changes(),
                RowAction::Type { key, value } => {
                    self.panel.type_into(&key, &value);
                    self.panel.take_the_keyboard();
                    self.redraw();
                }
                RowAction::SaveKnown => {
                    let said = viewer_host::about::saved_beside(&self.viewer, &self.path);
                    viewer_host::tell!("{said}");
                }
                said @ (RowAction::Say { .. } | RowAction::TakeOutKnown(_)) => {
                    self.say_of_it(&said);
                }
                RowAction::Activate(_)
                | RowAction::Toggle { .. }
                | RowAction::Extract { .. }
                | RowAction::Inert => {}
            },
            Some(Hit::Redraw) => self.redraw(),
            Some(Hit::Nothing) | None => {}
        }
    }

    /// Whether a key with these held is one the panel's list may take: only the list of pages has any with
    /// Control or Alt, which choose there and move.
    pub(crate) const fn the_panel_hears(&self) -> bool {
        !(self.alt || self.control) || self.panel.shows_pages()
    }

    /// A key pressed while the keyboard is in the panel's list, and whether the list took it: the ones
    /// that move among its rows, Enter, Space and Escape. Every other key keeps the meaning it has over
    /// the page, as in a toolkit's list.
    pub(crate) fn panel_key(&mut self, key: viewer_host::Key) -> bool {
        use viewer_host::Key;

        if !self.panel.has_the_keyboard() {
            return false;
        }
        if self.panel.shows_pages() {
            return self.key_in_the_pages(key);
        }
        let step = match key {
            Key::Up => Step::Up,
            Key::Down => Step::Down,
            Key::Left => Step::Close,
            Key::Right => Step::Open,
            Key::PageUp => Step::PageUp,
            Key::PageDown => Step::PageDown,
            Key::Home => Step::First,
            Key::End => Step::Last,
            Key::Space | Key::Enter => Step::Act,
            Key::Escape => {
                self.panel.leave_the_keyboard();
                self.redraw();
                return true;
            }
            _ => return false,
        };
        // A window not yet up has no height for a list to scroll in.
        let (height, scale) = self.panel_extent().unwrap_or((0, 1.0));
        let layers = self.layers();
        let mut panel = std::mem::take(&mut self.panel);
        let hit = panel.step(step, self.content(&layers), height, scale);
        self.panel = panel;
        if key == Key::Enter && hit.goes_there() {
            self.panel.leave_the_keyboard();
            self.redraw();
        }
        self.act_in_the_panel(Some(hit));
        true
    }

    /// A wheel notch: the About card, the panel's list, or the page — and under Ctrl, a zoom.
    pub(crate) fn wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        // A synchronous sound or movie holds the reader; the title already says so (ADRs 3343,
        // 3853).
        if self.held().is_some() {
            return;
        }
        // A window not yet up — or none, headless — has no height for a list to scroll in, and
        // the page's scroll is in device pixels at scale 1 there.
        let window = self.window();
        let scale = window.map_or(1.0, |(_, _, scale)| scale);
        // The shared row's travel, so a notch and a finger's travel move the page as far here as
        // in the other two windows (ADR 2274). **Both axes**, because a touchpad's two fingers
        // move across as readily as down, and a page wider than the window is scrolled across by
        // them (ADR 2856); a list scrolls down only, and takes `by`.
        let travel = wheel_travel(delta, scale);
        let (across, by) = travel.distance();
        let (across, by) = (-across, -by);
        // A menu that is open is about a place on the page, and the page stays under it.
        if self.context_menu.is_some() {
            return;
        }
        if self.menu.shown {
            self.wheel_the_menu(by > 0.0);
            return;
        }
        if self.smaller_card.shown() {
            self.wheel_the_smaller(by > 0.0);
            return;
        }
        if self.commands.search.shown {
            self.wheel_the_commands(by);
            return;
        }
        if self.about.shown {
            let Some((_, height, _)) = window else {
                return;
            };
            let lines = self.on_the_card().lines().count();
            self.about.scroll(by, lines, height, scale);
            self.redraw();
            return;
        }
        if !self.control && self.wheel_the_note(at(self.cursor), by) {
            return;
        }
        // The tools have nothing to scroll, and the page beneath them is not what was pointed at.
        if self.tool_at(at(self.cursor)).is_some() {
            return;
        }
        // In the grid it is one of the pictures of the pages.
        if self.control && self.grid.is_open() {
            self.size_the_grid(self.grid_size.side() * (-by / WHEEL_DOUBLES).exp2());
            return;
        }
        // Ctrl is a magnification of the *page*, and the sidebar has no scale to change — so a
        // notch over the sidebar still zooms the page, with **no anchor**: there is no point of
        // the page under the pointer to hold, and `None` is the core's word for that. A whole
        // notch is a step and a part of one a proportion of a step, `viewer_host::ZoomTravel`'s
        // rule for every window.
        if self.control {
            let at = (!self.over_panel()).then(|| self.on_page(self.cursor));
            for command in ZoomTravel::of(travel).commands(&self.viewer, scale, at) {
                self.dispatch(command);
            }
            return;
        }
        if self.over_panel() {
            if self.wheel_the_comments(by) || self.wheel_the_finds(by) {
                return;
            }
            let Some((height, _)) = self.panel_extent() else {
                return;
            };
            let layers = self.layers();
            let mut panel = std::mem::take(&mut self.panel);
            panel.scroll(by, self.content(&layers), height, scale);
            self.panel = panel;
            self.redraw();
        } else {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a pointer position in window pixels, which is thousands"
            )]
            let at = (self.cursor.0 as f32, self.cursor.1 as f32);
            // Over an `/F 3` picture that overflows its rectangle the wheel is the picture's
            // scrolling interface (ADR 3901).
            let (across, by) = (across * scale, by * scale);
            if !self.scroll_the_picture(at, (across, by)) {
                // A field the core's focus never reached is one no scroll that turns the page
                // would commit, so the scroll ends its typing (ADR 10050).
                if self.typing.is_some_and(Typing::is_a_field_unfocused) {
                    self.leave_field(None);
                    self.typing = None;
                    self.obscured = None;
                }
                self.dispatch(Command::Scroll { dx: across, dy: by });
            }
        }
    }

    /// A touchpad's pinch: the page magnified by what the fingers travelled, about the point
    /// under the pointer, as `viewer_host::gesture` turns it into a zoom (ADR 2856).
    pub(crate) fn pinch(&mut self, delta: f64) {
        if self.about.shown {
            return;
        }
        if self.grid.is_open() {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "how far two fingers went apart, a part of one"
            )]
            let times = 1.0 + delta as f32;
            self.size_the_grid(self.grid_size.side() * times);
            return;
        }
        let Some((_, _, scale)) = self.window() else {
            return;
        };
        let at = (!self.over_panel()).then(|| self.on_page(self.cursor));
        for command in viewer_host::pinch(delta).commands(&self.viewer, scale, at) {
            self.dispatch(command);
        }
    }

    /// The touchpad's two-finger double tap: the page's width, and back again on the next one —
    /// `viewer_host::SmartZoom`'s choice, about the point under the pointer (ADR 2856).
    pub(crate) fn smart_zoom(&mut self) {
        if self.about.shown {
            return;
        }
        let Some((_, _, scale)) = self.window() else {
            return;
        };
        let Some(showing) = viewer_host::magnification(&self.viewer, scale) else {
            return;
        };
        let at = (!self.over_panel()).then(|| self.on_page(self.cursor));
        // A copy, so that the tap can dispatch through `self` while it decides.
        let mut smart = self.smart_zoom;
        smart.tap(showing, |zoom| {
            self.dispatch(Command::Zoom { zoom, at });
            viewer_host::magnification(&self.viewer, scale)
        });
        self.smart_zoom = smart;
    }
}

/// The rows of *What I Changed* as the panel has them, and of which document and list they are.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    /// The document and [`viewer_core::Viewer::past_count`] of the list, or nothing before the first.
    of: Option<(viewer_core::DocumentId, u64)>,
    /// Its rows.
    rows: Vec<viewer_host::PanelRow>,
}

/// The `/EmbeddedFiles` keys of the rows carrying one of §12.3.6's pictures of an attachment.
///
/// In the order the panel draws them, which is what `Sidebar::visible_previews` indexes into:
/// `viewer_host::panel::Picture` says which rows have one, and `RowAction::Extract` carries the
/// key `Query::AttachmentPreview` names a file by.
fn preview_keys(rows: &[viewer_host::PanelRow], out: &mut Vec<String>) {
    for row in rows {
        if row
            .picture
            .is_some_and(viewer_host::panel::Picture::wants_the_files_own_picture)
            && let RowAction::Extract { name } = &row.action
        {
            out.push(name.clone());
        }
        preview_keys(&row.children, out);
    }
}
