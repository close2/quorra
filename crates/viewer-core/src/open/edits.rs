//! What a person did to the open document: resolved, applied, logged and replayed.
//!
//! The view state is an edit log beside the immutable `Document` (ADR 1787), so everything here
//! changes [`Open::view`] and never the file.

use std::collections::BTreeMap;

use pdf_render::Point;
use pdf_syntax::ObjectId;

use super::{Done, Open};

/// What the document did to its own fields beside the log of what a person did (ADR 10051).
#[derive(Debug, Default)]
pub(crate) struct Beside {
    /// What moved, by how many entries of the log stood before it.
    moved: BTreeMap<usize, pdf_model::view::MovedFields>,
    /// Whether the command being carried out has added to the log, so that what the document did
    /// in answer to it is undone with it.
    logged: bool,
}

impl Open {
    /// Turns what a host asked for into what was done, or `None` where nothing was.
    ///
    /// The one place [`crate::Edit`] and [`Done`] meet. A field's value passes through unchanged;
    /// a markup is resolved *here*, against the selection and the page as they are now, because
    /// the log has to record geometry rather than an intention — see [`Done`].
    ///
    /// `None` for a markup with nothing selected, with no page interpreted, or on a page reached
    /// without an identity ([`pdf_model::Pages::detached`]'s, which is §12.7.7's template): each is a
    /// request this crate cannot turn into an annotation, and adding an empty one would be worse
    /// than doing nothing.
    ///
    /// `drag` is a drag's two ends with the page both are on, and `dropped` a point with its page,
    /// **already in default user space**; they are parameters rather than something read here
    /// because the map from the viewport is the *viewer's*: it needs the viewport's size and the
    /// display's scale, which are properties of
    /// the window and not of an open document. Everything else a resolution needs — the page, the
    /// selection, the page transform — is this type's.
    pub(crate) fn resolve(
        &self,
        edit: crate::command::Edit,
        drag: Option<(usize, [(f32, f32); 2])>,
        dropped: Option<(usize, (f32, f32))>,
    ) -> Option<Done> {
        match edit {
            crate::command::Edit::SetField { field, value } => Some(Done::filled(field, value)),
            crate::command::Edit::ChooseFile {
                field,
                pathname,
                bytes,
                mime,
            } => Some(Done::ChooseFile {
                field,
                pathname,
                bytes,
                mime,
                past_read_only: false,
            }),
            crate::command::Edit::Detach { name } => Some(Done::Detach { name }),
            crate::command::Edit::Attach {
                bytes,
                name,
                description,
                mime,
                home,
            } => {
                let home = match home {
                    crate::command::AttachHome::Document => pdf_model::view::FilingHome::Document,
                    crate::command::AttachHome::Page { .. } => {
                        // The page under the point rather than the current page, for the reason
                        // `Markup` takes the selection's: Table 29's continuous arrangements
                        // put several on the screen, and a person dropped the file on one.
                        let (index, point) = dropped?;
                        let page = self.page(index)?;
                        pdf_model::view::FilingHome::Page {
                            page: page.id?,
                            rect: pdf_model::attachment::filing::rect_around(point),
                        }
                    }
                };
                Some(Done::Attach {
                    filing: pdf_model::view::Filing {
                        bytes,
                        name,
                        description,
                        media_type: mime,
                        home,
                    },
                })
            }
            crate::command::Edit::SetFreeText { annotation, text } => {
                Some(Done::SetFreeText { annotation, text })
            }
            crate::command::Edit::SetNoteText { annotation, text } => {
                Some(Done::SetNoteText { annotation, text })
            }
            crate::command::Edit::Reply { to, text } => Some(Done::Reply { to, text }),
            crate::command::Edit::State { to, state } => Some(Done::State { to, state }),
            crate::command::Edit::Delete { annotation } => Some(Done::Delete { annotation }),
            crate::command::Edit::Move { annotation, .. } => {
                // The drag's two ends, already in the page's default user space: their
                // difference is the translation.
                let (_, [from, to]) = drag?;
                Some(Done::Move {
                    annotation,
                    by: [to.0 - from.0, to.1 - from.1],
                })
            }
            crate::command::Edit::Resize { annotation, .. } => {
                // The drag's two corners, already in the page's default user space; a rectangle
                // the model would decline — no width or no height — logs nothing, as a drag off
                // the page does.
                let (_, [from, to]) = drag?;
                let to = [from.0, from.1, to.0, to.1];
                self.view.resizing(&self.document, annotation, to).ok()?;
                Some(Done::Resize { annotation, to })
            }
            crate::command::Edit::Note { text, .. } => {
                // The page under the point, for `Attach`'s reason: a person put the note there.
                let (index, (x, y)) = dropped?;
                let page = self.page(index)?;
                Some(Done::Note {
                    page: page.id?,
                    at: [x, y],
                    text,
                })
            }
            crate::command::Edit::FreeText { colour, .. } => {
                // The page the box was drawn on, for `Note`'s reason: Table 29's arrangements put
                // pages other than the current one on the screen.
                let (index, [from, to]) = drag?;
                let page = self.page(index)?;
                Some(Done::FreeText {
                    page: page.id?,
                    rect: [from.0, from.1, to.0, to.1],
                    colour,
                })
            }
            crate::command::Edit::Markup { kind, colour } => self.marked_up(kind, colour),
        }
    }

    /// [`crate::Edit::Markup`] resolved against the selection as it is now: one entry per page
    /// the selection crosses, each with its quadrilaterals in default user space.
    fn marked_up(&self, kind: pdf_model::view::Markup, colour: [f32; 3]) -> Option<Done> {
        // The *selection's* pages rather than the current one: a mark-up is over what is
        // selected, and Table 29's continuous arrangements let a person scroll on after
        // selecting without having changed what they chose — and select across a row
        // boundary in the first place, which is why this is a page at a time.
        let mut marked: Vec<(ObjectId, Vec<[f32; 8]>)> = Vec::new();
        for (index, range) in self.spans() {
            let Some(readback) = self.readback(index) else {
                continue;
            };
            let quads = crate::select::quads_for(&readback.placed, range);
            let page = self.page(index)?;
            // §12.5.6.10's `/QuadPoints` is in default user space and everything this
            // crate answers with is in the display list's, so the shapes go back through
            // the transform that put them there. A page transform is a similarity with a
            // flip and is always invertible; the `?` is the type system's rather than a
            // case.
            let back = pdf_model::content::page_transform(&page).invert()?;
            let quads = quads
                .into_iter()
                .map(|quad| {
                    let mut mapped = [0.0; 8];
                    for (corner, out) in quad
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .zip(mapped.as_chunks_mut::<2>().0)
                    {
                        let point = back.apply(Point {
                            x: corner[0],
                            y: corner[1],
                        });
                        out[0] = point.x;
                        out[1] = point.y;
                    }
                    mapped
                })
                .collect::<Vec<[f32; 8]>>();
            if !quads.is_empty() {
                marked.push((page.id?, quads));
            }
        }
        (!marked.is_empty()).then_some(Done::Markup {
            pages: marked,
            kind,
            colour,
        })
    }

    /// Replays the log up to the cursor onto a state that has none of it applied, putting back
    /// after each entry what the document did to its fields there ([`Self::beside`]): what its
    /// opening set, before the first entry, among it.
    ///
    /// Undo and redo are *replays* rather than inverses, and that is the decision: an inverse
    /// would have to remember what each edit replaced — which for a field with no `/V` is "no
    /// value at all", a state distinct from every value — and would drift from the log the moment
    /// two edits touched one field. Replaying costs one pass over the log per undo, and the log
    /// is what a person did in one sitting.
    pub(crate) fn replay(&mut self) {
        let log = std::mem::take(&mut self.log);
        self.view.clear_all_fields();
        self.view.clear_all_additions();
        self.view.clear_all_free_text();
        self.view.clear_all_attachments();
        self.view.clear_all_rearrangements();
        self.view.clear_added_pages();
        self.restand();
        self.move_beside(0);
        for (at, edit) in log.iter().take(self.cursor).enumerate() {
            self.apply(edit);
            self.move_beside(at.saturating_add(1));
        }
        self.log = log;
        // Everything the replay moved is what the log and `beside` say already.
        let _ = self.view.take_moved_fields();
        // An undo may have taken an added page away, the one being read among them.
        self.recount();
        self.page_index = self.page_index.min(self.page_count.saturating_sub(1));
        // The page's ink depends on the values, so the display list and every readback are stale.
        self.stale();
    }

    /// Puts the fields where the document itself had put them after the log's first `after`
    /// entries.
    fn move_beside(&mut self, after: usize) {
        if let Some(moved) = self.beside.moved.get(&after) {
            self.view.move_fields(moved);
            self.restand();
        }
    }

    /// Keeps what moved the fields since the last entry and is no entry itself, beside the entry
    /// it followed (ADR 10051).
    ///
    /// Undone entries stay to be redone: a script's timer writing a value is no reason for a
    /// person to lose them.
    fn keep_beside(&mut self) {
        if let Some(moved) = self.view.take_moved_fields() {
            self.beside
                .moved
                .entry(self.cursor)
                .or_default()
                .then(moved);
        }
    }

    /// [`Self::keep_beside`] at the end of a command, as a step of its own to undo where the
    /// command was a person's act and logged nothing.
    ///
    /// A button that resets the form is one gesture and undoes as one. What a commit's own scripts
    /// or the next field's `/Fo` do in the same command goes with the commit, and what a page
    /// turned or a timer sets off is no step, since nobody did it. **A page added always is one**:
    /// its objects take numbers, which an edit undone before it and redone after it would find
    /// taken (ADR 10082).
    pub(crate) fn keep_what_the_document_did(&mut self, persons_act: bool) {
        let logged = std::mem::take(&mut self.beside.logged);
        if logged {
            self.keep_beside();
            return;
        }
        let Some(moved) = self.view.take_moved_fields() else {
            return;
        };
        if persons_act || moved.adds_pages() {
            self.log_applied(Done::Acted);
            self.beside.moved.insert(self.cursor, moved);
            self.beside.logged = false;
        } else {
            self.beside
                .moved
                .entry(self.cursor)
                .or_default()
                .then(moved);
        }
    }

    /// Applies one entry of the log to the state the entries before it made.
    ///
    /// [`Self::replay`] applies each surviving entry in turn, and [`Self::commit`] applies the one
    /// it adds and no other, so a document's scripts run once for what a person did when they did
    /// it — Table 199's `/K` "shall be performed when the user modifies a character in a text
    /// field or combo box or modifies the selection in a scrollable list box", not again at every
    /// later edit — and run again only where an undo or a redo rebuilds the state (ADR 1787).
    fn apply(&mut self, edit: &Done) {
        match edit {
            // An attach the log holds was accepted when it was made, and the name it was
            // refused for cannot have arrived since — the log is the only writer — so a
            // refusal here is not a case; `let _ =` says so rather than unwrapping.
            Done::Attach { filing } => {
                let _ = self.view.attach(&self.document, filing.clone());
            }
            Done::Detach { name } => {
                self.view.detach(&self.document, name);
            }
            Done::SetField {
                field,
                value,
                past_read_only,
            } => {
                let level = self.view.reaches_read_only();
                self.view.reach_read_only(*past_read_only);
                self.view.set_field(&self.document, field, value);
                self.view.reach_read_only(level);
            }
            // The sentence a refusal carries was said when the commit was made; a replay
            // reaches the same outcome and has nobody new to tell.
            Done::CommitField { field } => {
                let _ = self.view.commit_field(&self.document, field);
            }
            Done::AbandonField { field } => {
                self.view.abandon_typing(&self.document, field);
            }
            Done::ChooseFile {
                field,
                pathname,
                bytes,
                mime,
                past_read_only,
            } => {
                let level = self.view.reaches_read_only();
                self.view.reach_read_only(*past_read_only);
                self.view.choose_file(
                    &self.document,
                    field,
                    pdf_model::view::ChosenFile {
                        pathname: pathname.clone(),
                        media_type: mime.clone(),
                        bytes: bytes.as_ref().to_vec(),
                    },
                );
                self.view.reach_read_only(level);
            }
            Done::Markup {
                pages,
                kind,
                colour,
            } => {
                for (page, quads) in pages {
                    self.view
                        .add_markup(&self.document, *page, *kind, *colour, quads);
                }
            }
            Done::FreeText { page, rect, colour } => {
                self.view
                    .add_free_text(&self.document, *page, *rect, "", *colour);
            }
            Done::SetFreeText { annotation, text } => {
                self.view.set_free_text(&self.document, *annotation, text);
            }
            Done::SetNoteText { annotation, text } => {
                self.view.set_note_text(&self.document, *annotation, text);
            }
            Done::Note { page, at, text } => {
                self.view.add_note(&self.document, *page, *at, text);
            }
            // A refusal was said when the edit was made, and an entry is logged only where there
            // was none; a replay reaches the same outcome and has nobody new to tell.
            Done::Reply { to, text } => {
                let _ = self.view.add_reply(&self.document, *to, text);
            }
            Done::State { to, state } => {
                let _ = self.view.set_state(&self.document, *to, *state);
            }
            Done::Delete { annotation } => {
                let _ = self.view.remove_annotation(&self.document, *annotation);
            }
            Done::Move { annotation, by } => {
                let _ = self.view.move_annotation(&self.document, *annotation, *by);
            }
            Done::Resize { annotation, to } => {
                let _ = self
                    .view
                    .resize_annotation(&self.document, *annotation, *to);
            }
            // What the import declined was said when it was applied; a replay reaches the same
            // outcome and has nobody new to tell.
            Done::Import { data } => {
                let _ = self.view.place_imported(&self.document, data);
            }
            // The whole of it is beside the entry (`Self::move_beside`).
            Done::Acted => {}
        }
    }

    /// Whether a save would write anything the file does not hold.
    ///
    /// Asked of the state and not of the log (ADR 9527): a new edit after an undo stands at the
    /// saved position with another edit in it, and an import's field values and a reset reach the
    /// file with no entry of the log at all.
    pub(crate) fn dirty(&self) -> bool {
        self.view.unsaved()
    }

    /// The unsaved mark where it is not what the host was last told, counted as told: what
    /// `Event::Dirty` carries.
    pub(crate) fn mark_moved(&mut self) -> Option<bool> {
        let dirty = self.dirty();
        (std::mem::replace(&mut self.mark.told, dirty) != dirty).then_some(dirty)
    }

    /// Runs `opening` — the document's own scripts as it opens — and counts what they set as the
    /// document's state at opening rather than as unsaved work, where nothing was unsaved before.
    ///
    /// No work of a person's is in it, and the document does the same to itself at its next
    /// opening, so nothing is lost where it is not saved (ADR 9527).
    pub(crate) fn as_it_opens<T>(&mut self, opening: impl FnOnce(&mut Self) -> T) -> T {
        let clean = !self.dirty();
        let done = opening(self);
        if clean {
            self.view.mark_saved();
        }
        self.keep_beside();
        done
    }

    /// Keeps the work of the bytes just made for the host to write. The unsaved mark stays until
    /// the host says they are on disk ([`Self::written`]).
    pub(crate) fn handing(&mut self) {
        self.mark.handed = Some(Box::new(self.view.work()));
    }

    /// The host's word that the bytes last handed are on disk, so the file holds the work they
    /// were made of, whatever has changed since; with nothing handed, nothing changes.
    pub(crate) fn written(&mut self) {
        if let Some(work) = self.mark.handed.take() {
            self.view.mark_written(*work);
        }
    }

    /// Adds one resolved edit to the log and applies it.
    pub(crate) fn commit(&mut self, done: Done) {
        // The state is the replay of the log up to the cursor already — an undo or a redo replayed
        // it and every commit since applied its own entry — so the new entry is applied to it
        // alone (ADR 1787).
        self.keep_beside();
        self.apply(&done);
        self.log_applied(done);
        // The page's ink depends on the values, so the display list and every readback are stale.
        self.stale();
    }

    /// Logs an edit the state already holds, as the last step an undo takes back.
    ///
    /// A new edit after an undo discards what was undone: the log is one sequence with a cursor,
    /// which is what makes a replay of its prefix the whole of the state.
    fn log_applied(&mut self, done: Done) {
        self.log.truncate(self.cursor);
        self.beside.moved.split_off(&self.cursor.saturating_add(1));
        self.log.push(done);
        self.cursor = self.log.len();
        self.beside.logged = true;
        // What moved the fields is the entry itself, which a replay applies again.
        let _ = self.view.take_moved_fields();
    }

    /// Commits what was typed into one field, and logs the commit where there was one.
    ///
    /// `None` where nothing was being typed into the field, which leaves the log alone: an entry
    /// that did nothing would be an undo step over nothing. The view is committed in place rather
    /// than through [`Self::commit`]'s replay, because the entry's outcome is the one a replay
    /// would reach and the log up to the cursor is already applied.
    pub(crate) fn commit_field(
        &mut self,
        field: &pdf_model::view::QualifiedName,
    ) -> Option<pdf_model::view::Committed> {
        self.keep_beside();
        let committed = self.view.commit_field(&self.document, field);
        if committed == pdf_model::view::Committed::Nothing {
            return None;
        }
        self.log_applied(Done::CommitField {
            field: field.to_owned(),
        });
        // The formatted value, a value put back and a recalculated total are all ink.
        self.stale();
        Some(committed)
    }

    /// Logs the annotations an import already placed (`Done::Import`), for
    /// [`Self::commit_field`]'s reason: the view holds them now, so the entry is logged without
    /// being applied a second time. The field values it stated are no part of what the entry
    /// applies, so they are kept beside it.
    pub(crate) fn log_import(&mut self, data: std::sync::Arc<pdf_model::forms_data::FormsData>) {
        let moved = self.view.take_moved_fields();
        self.log_applied(Done::Import { data });
        if let Some(moved) = moved {
            self.beside.moved.insert(self.cursor, moved);
        }
    }

    /// Abandons what was typed into one field since its last commit, and logs it where there was
    /// anything to abandon, answering whether there was (ADR 2756).
    pub(crate) fn abandon_field(&mut self, field: &pdf_model::view::QualifiedName) -> bool {
        self.keep_beside();
        if !self.view.abandon_typing(&self.document, field) {
            return false;
        }
        self.log_applied(Done::AbandonField {
            field: field.to_owned(),
        });
        // The value put back is ink.
        self.stale();
        true
    }

    /// The activation §12.5.1 describes, for an annotation that has one of §12.5.6.14's windows.
    ///
    /// ISO 32000-2 §12.5.1:
    ///
    /// > When the user activates the annotation by clicking it, it exhibits its associated
    /// > object, such as by opening a popup window displaying a text note
    ///
    /// The clause says *exhibits*, not *toggles*: what a second click does is not in the standard,
    /// and closing the window is the choice every reader of a sticky note makes. Recorded as a
    /// choice. Returns whether anything changed, which is what tells the caller to repaint.
    ///
    /// **The click is written where a script's `popupOpen` is**, the view state's map of windows:
    /// Table 186's `/Open` is "\[a] flag specifying whether the popup annotation shall *initially*
    /// be displayed open", so the file states the first frame and the map every change since, and
    /// whichever of a person and a script wrote last is the window's state (ADR 1720).
    pub(crate) fn toggle_popup(&mut self, annotation: ObjectId) -> bool {
        let Some(page) = self.shown_page() else {
            return false;
        };
        // Either end of Table 172's `/Popup`: a click lands on the *markup* annotation, and a
        // host with a close button on the window has the popup itself. Read as the view holds the
        // page, so that a note an import placed this session opens as it will after a save
        // (ADR 7990).
        let popup = pdf_model::popup::popup_in_view(&self.document, &self.view, annotation)
            .unwrap_or(annotation);
        // A thread's window may itself be hidden, by its own `/F` or a hide action; the annotation's
        // own then stands alone on the page, and is the one there is to open.
        let windows = pdf_model::popup::popups(&self.document, page, &self.view);
        let Some((window, state)) = windows
            .iter()
            .find(|window| window.annotation == popup)
            .or_else(|| {
                windows
                    .iter()
                    .find(|window| window.parent == Some(annotation))
            })
            .map(|window| (window.annotation, window.open))
        else {
            return false;
        };
        self.view.set_popup_open(window, !state);
        true
    }
}
