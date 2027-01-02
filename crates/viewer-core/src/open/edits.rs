//! What a person did to the open document: resolved, applied, logged and replayed.
//!
//! The view state is an edit log beside the immutable `Document` (ADR 1787), so everything here
//! changes [`Open::view`] and never the file.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::ObjectId;

use super::past::{Before, Noted};
use super::{Done, Open};

/// What the document did to its own fields beside the log of what a person did (ADR 10051), and
/// which act made each entry of the log.
///
/// **An act is a number.** Every command is one, and one that ends a typing before it does its own
/// work is two. A script that puts a question ends in a later command, behind questions of other
/// acts perhaps, and the number it was run under says whose work it did (ADR 10146).
#[derive(Debug)]
pub(crate) struct Beside {
    /// What moved, by how many entries of the log stood before it.
    pub(super) moved: BTreeMap<usize, pdf_model::view::MovedFields>,
    /// What was said of how fields and annotations look and is in no entry, by how many entries of the
    /// log stood before it (ADR 11284).
    looks: BTreeMap<usize, pdf_model::view::Looks>,
    /// The act that made each entry, in the log's order.
    acts: Vec<u64>,
    /// What each entry was, in the log's order, as the list of what was done says it.
    pub(super) noted: Vec<Noted>,
    /// The saves of this document, each at its place in the log, for the list of what was done
    /// (ADR 11258).
    pub(super) saves: Vec<super::past::SavePoint>,
    /// How often the list of what was done came to be another one ([`crate::Viewer::past_count`]).
    pub(super) told: u64,
    /// The act being carried out.
    act: u64,
    /// The last number given to an act.
    latest: u64,
}

impl Default for Beside {
    fn default() -> Self {
        Self {
            moved: BTreeMap::new(),
            looks: BTreeMap::new(),
            acts: Vec::new(),
            noted: Vec::new(),
            saves: Vec::new(),
            told: 0,
            act: FIRST_ACT,
            latest: FIRST_ACT,
        }
    }
}

/// The act of what an undo or a redo does again, which is no act of its own: the entries of the log
/// it does again are other acts' already.
const REPLAYED: u64 = 0;

/// The first act of a document's.
const FIRST_ACT: u64 = REPLAYED + 1;

/// Whose doing it is that a document moves its own fields, which decides how it is undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doing {
    /// The document's alone: a page turned, a timer, a save.
    Documents,
    /// A person's: a press, a control activated, the focus moved, a file they chose or asked for.
    Persons,
    /// A person's answer to a question a script waits on.
    Answers,
}

impl Open {
    /// Turns what a host asked for into what was done, or `None` where nothing was.
    ///
    /// The one place [`crate::Edit`] and [`Done`] meet. A field's value passes through unchanged;
    /// a markup is resolved *here*, against the selection and the page as they are now, because
    /// the log has to record geometry rather than an intention — see [`Done`].
    ///
    /// `None` for a markup with nothing selected or with no page interpreted: each is a request
    /// this crate cannot turn into an annotation, and adding an empty one would be worse than doing
    /// nothing. A page no save can write is asked about first ([`Self::unwritable`]).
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
            crate::command::Edit::SetField { field, value }
            | crate::command::Edit::Turn { field, value, .. } => Some(Done::filled(field, value)),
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
            crate::command::Edit::SetInformation { key, value } => {
                Some(Done::SetInformation { key, value })
            }
            crate::command::Edit::TakeOutMetadata { name } => Some(Done::TakeOutMetadata { name }),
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
            crate::command::Edit::Comments { annotations, deed } => {
                Some(Done::Comments { annotations, deed })
            }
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
            crate::command::Edit::Redact { at, fill } => self.marked_out(at, fill, drag),
            crate::command::Edit::DiscardRedactions => Some(Done::DiscardRedactions),
            crate::command::Edit::Pages { which, work } => self.page_work(&which, work),
        }
    }

    /// Why nothing can be put on the page `edit` is on, where a save could not write it there: a
    /// mark names its page by the page's object, and this page is none.
    ///
    /// Asked before the edit is made, since a mark a save would leave out is lost work (ADR
    /// 10337). `drag` and `dropped` are [`Self::resolve`]'s.
    pub(crate) fn unwritable(
        &self,
        edit: &crate::command::Edit,
        drag: Option<(usize, [(f32, f32); 2])>,
        dropped: Option<(usize, (f32, f32))>,
    ) -> Option<String> {
        use crate::command::{AttachHome, Edit};
        let pages: Vec<usize> = match edit {
            Edit::Attach {
                home: AttachHome::Page { .. },
                ..
            }
            | Edit::Note { .. } => dropped.map(|(index, _)| index).into_iter().collect(),
            Edit::FreeText { .. } => drag.map(|(index, _)| index).into_iter().collect(),
            Edit::Redact {
                at: crate::Marking::Area { .. },
                ..
            } => drag.map(|(index, _)| index).into_iter().collect(),
            Edit::Markup { .. }
            | Edit::Redact {
                at: crate::Marking::Selected,
                ..
            } => self.spans().into_iter().map(|(index, _)| index).collect(),
            _ => return None,
        };
        let index = pages
            .into_iter()
            .find(|index| self.page(*index).is_some_and(|page| page.id.is_none()))?;
        Some(format!(
            "page {} has no object of its own that a save could write a mark on (ISO 32000-2 \
             §7.7.3.2) — nothing was added",
            index.saturating_add(1)
        ))
    }

    /// [`crate::Edit::Markup`] resolved against the selection as it is now: one entry per page
    /// the selection crosses, each with its quadrilaterals in default user space.
    fn marked_up(&self, kind: pdf_model::view::Markup, colour: [f32; 3]) -> Option<Done> {
        let pages = self.selected_places(|page, _, placed, range| {
            crate::redaction::in_user_space(page, crate::select::quads_for(placed, range))
        })?;
        (!pages.is_empty()).then_some(Done::Markup {
            pages,
            kind,
            colour,
        })
    }

    /// The pages the selection crosses, each with the quadrilaterals of its part, in default user space.
    ///
    /// The *selection's* pages rather than the current one: a mark is over what is selected, and Table
    /// 29's continuous arrangements let a person scroll on after selecting without having changed what
    /// they chose — and select across a row boundary in the first place, which is why this is a page at
    /// a time.
    ///
    /// `shaped` says what stands over a page's part: a markup covers its lines, and a mark for removal
    /// covers what asks for those letters alone ([`crate::redaction::over_the_words`]). It is given the
    /// page, what it reads as, where that stands, and the part.
    fn selected_places(
        &self,
        shaped: impl Fn(
            &pdf_model::Page,
            &str,
            &[pdf_model::content::Placed],
            (usize, usize),
        ) -> Option<Vec<[f32; 8]>>,
    ) -> Option<Vec<(ObjectId, Vec<[f32; 8]>)>> {
        let mut marked = Vec::new();
        for (index, range) in self.spans() {
            let Some(readback) = self.readback(index) else {
                continue;
            };
            let page = self.page(index)?;
            let quads = shaped(&page, &readback.text, &readback.placed, range)?;
            if !quads.is_empty() {
                marked.push((page.id?, quads));
            }
        }
        Some(marked)
    }

    /// [`crate::Edit::Redact`] resolved: one mark for each page of a selection, for an area, or for each
    /// place found, less those that are marked so already.
    fn marked_out(
        &self,
        at: crate::Marking,
        fill: pdf_model::view::MarkFill,
        drag: Option<(usize, [(f32, f32); 2])>,
    ) -> Option<Done> {
        let (words, mut places) = match at {
            crate::Marking::Selected => (
                crate::Viewer::copied_text(self).unwrap_or_default(),
                self.selected_places(crate::redaction::over_the_words)?,
            ),
            crate::Marking::Area { .. } => {
                let (index, [from, to]) = drag?;
                let quad = crate::redaction::rectangle(from, to)?;
                (String::new(), vec![(self.page(index)?.id?, vec![quad])])
            }
            crate::Marking::Places { words, places } => {
                let mut pages: BTreeMap<usize, Option<ObjectId>> = BTreeMap::new();
                let mut found = Vec::with_capacity(places.len());
                for place in places.iter() {
                    let page = *pages
                        .entry(place.page)
                        .or_insert_with(|| self.page(place.page).and_then(|page| page.id));
                    if let Some(page) = page
                        && !place.quads.is_empty()
                    {
                        found.push((page, place.quads.clone()));
                    }
                }
                (words, found)
            }
        };
        // Bits, because a place is the same one only where every corner is.
        let corners = |quads: &[[f32; 8]]| -> Vec<u32> {
            quads.iter().flatten().map(|edge| edge.to_bits()).collect()
        };
        let marked: std::collections::HashSet<(ObjectId, Vec<u32>)> = self
            .view
            .redaction_places()
            .map(|(page, quads)| (page, corners(&quads)))
            .collect();
        places.retain(|(page, quads)| !marked.contains(&(*page, corners(quads))));
        (!places.is_empty()).then_some(Done::Redact {
            places,
            fill,
            words,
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
        self.past_moved();
        self.keep_looks(false);
        let stood = self.standing_pages(None);
        self.play();
        // Everything the replay moved is what the log and `beside` say already.
        let _ = self.view.take_moved_fields();
        let _ = self.view.take_looks();
        // An undo may have taken an added page away, the one being read among them.
        self.recount();
        self.follow_the_pages(stood);
        self.page_index = self.page_index.min(self.page_count.saturating_sub(1));
        // And what a full field did not take was said when it was entered.
        let _ = self.view.take_left_out();
        // Of what is read, the pages this reaches go ([`Self::stale`] asks the state which).
        self.stale();
    }

    /// What `reads` finds in the document as it was after the log's first `entries`, which then is again
    /// as it was: no page is read anew, and nothing says that anything was done.
    ///
    /// It costs what an undo's replay costs, and nothing where the document stands there.
    pub(crate) fn as_it_was_after<T>(
        &mut self,
        entries: usize,
        reads: impl FnOnce(&Self) -> T,
    ) -> T {
        if entries == self.cursor {
            return reads(self);
        }
        let then = self.view.clone();
        let now = std::mem::replace(&mut self.view, then);
        let (document, stood) = (Arc::clone(&self.document), self.stood.clone());
        let (cursor, pages, act) = (self.cursor, self.page_count, self.beside.act);
        let in_order = self.in_order.take();
        self.cursor = entries.min(self.log.len());
        self.play();
        self.recount();
        self.in_order = self.view.has_page_order().then(Box::default);
        let read = reads(self);
        self.in_order = in_order;
        (self.view, self.document, self.stood) = (now, document, stood);
        (self.cursor, self.page_count, self.beside.act) = (cursor, pages, act);
        read
    }

    /// [`Self::replay`]'s passage over the log: the view, the document it stands in and nothing else.
    fn play(&mut self) {
        let log = std::mem::take(&mut self.log);
        self.go_on_with(REPLAYED);
        self.view.clear_all_fields();
        self.view.clear_all_additions();
        self.view.clear_all_free_text();
        self.view.clear_all_attachments();
        self.view.clear_all_information();
        self.view.clear_all_rearrangements();
        self.view.clear_added_pages();
        self.view.clear_all_looks();
        self.restand();
        self.move_beside(0);
        let out = self.taken_out(&log);
        for (at, edit) in log.iter().take(self.cursor).enumerate() {
            if out.get(at) == Some(&true) {
                // Nothing the document did rests on it ([`Self::taking_out`]), and what was added
                // after it is named by the numbers it had.
                self.view.numbers_at_least(self.numbers_after(at));
                self.look_beside(at.saturating_add(1), false);
                continue;
            }
            // An import adds its pages before the annotations that may be on them.
            if matches!(edit, Done::Import { .. }) {
                self.move_beside(at.saturating_add(1));
            }
            self.apply(edit);
            if !out.is_empty() {
                self.view.numbers_at_least(self.numbers_after(at));
            }
            self.move_beside(at.saturating_add(1));
        }
        for after in self.cursor.saturating_add(1)..=log.len() {
            self.look_beside(after, false);
        }
        self.log = log;
    }

    /// One deed done to several comments. One that refuses it is passed over: an answer taken away with
    /// what it answers is named too, and a stamp keeps the colours of its drawing.
    fn done_to_each(&mut self, annotations: &[ObjectId], deed: crate::command::CommentDeed) {
        use crate::command::CommentDeed;
        for annotation in annotations {
            match deed {
                CommentDeed::Colour(colour) => {
                    let _ = self.view.recolour(&self.document, *annotation, colour);
                }
                CommentDeed::State(state) => {
                    let _ = self.view.set_state(&self.document, *annotation, state);
                }
                CommentDeed::Delete => {
                    let _ = self.view.remove_annotation(&self.document, *annotation);
                }
            }
        }
    }

    /// Puts the fields where the document itself had put them after the log's first `after`
    /// entries.
    fn move_beside(&mut self, after: usize) {
        if let Some(moved) = self.beside.moved.get(&after) {
            self.view.move_fields(moved);
            self.restand();
        }
        self.look_beside(after, true);
    }

    /// Says again how things look, as it was said after the log's first `after` entries: all of it where
    /// the entry before it `stands`, and else what no undo takes back.
    fn look_beside(&mut self, after: usize, stands: bool) {
        let Some(looks) = self.beside.looks.get(&after) else {
            return;
        };
        if stands {
            self.view.put_looks(looks);
        } else {
            let mut looks = looks.clone();
            looks.keep_what_stands();
            self.view.put_looks(&looks);
        }
    }

    /// Keeps what was said of how things look since this was last asked, beside the entry it followed.
    /// What scripts said goes `with_the_entry` when that is undone; and else it stands, as a person's
    /// click on a button that shows a part of the form does (ADR 11284).
    fn keep_looks(&mut self, with_the_entry: bool) {
        let mut looks = self.view.take_looks();
        if looks.is_empty() {
            return;
        }
        if with_the_entry {
            looks.go_with_the_entry();
        }
        self.beside
            .looks
            .entry(self.cursor)
            .or_default()
            .then(looks);
    }

    /// Keeps what moved the fields since the last entry and is no entry itself, beside the entry
    /// it followed (ADR 10051).
    ///
    /// Undone entries stay to be redone: a script's timer writing a value is no reason for a
    /// person to lose them. **A page added always is a step**: its objects take numbers, which an
    /// edit undone before it and redone after it would find taken (ADR 10082).
    fn keep_beside(&mut self) {
        let own = self.made_the_last(self.beside.act);
        self.keep_beside_as(own);
    }

    /// [`Self::keep_beside`], where what moved is known to be the last entry's `own` doing or not.
    /// How things look goes with that entry where it is, or where values moved with it, which do.
    fn keep_beside_as(&mut self, own: bool) {
        let Some(moved) = self.view.take_moved_fields() else {
            self.keep_looks(own);
            return;
        };
        if moved.adds_pages() && !self.made_the_last(self.beside.act) {
            self.step_of(moved);
        } else {
            // What a script did after an edit may hold that edit in its place.
            if self.cursor > 0 {
                self.past_moved();
            }
            self.beside
                .moved
                .entry(self.cursor)
                .or_default()
                .then(moved);
            self.keep_looks(true);
        }
    }

    /// [`Self::keep_beside`] once a command is carried out, as a step of its own to undo where the
    /// command was a person's act and logged nothing.
    ///
    /// A button that resets the form is one gesture and undoes as one. What a commit's own scripts
    /// or the next field's `/Fo` do in the same command goes with the commit, and what a page
    /// turned or a timer sets off is no step, since nobody did it.
    pub(crate) fn keep_what_the_document_did(&mut self, doing: Doing) {
        match doing {
            Doing::Documents => self.keep_beside(),
            Doing::Persons if self.made_the_last(self.beside.act) => self.keep_beside(),
            Doing::Persons => {
                if let Some(moved) = self.view.take_moved_fields() {
                    self.step_of(moved);
                } else {
                    self.keep_looks(false);
                }
            }
            Doing::Answers => self.keep_what_an_answer_did(Some(self.beside.act)),
        }
    }

    /// Keeps what a script did once its question was answered, `act` being the one it ran in.
    ///
    /// **It goes with that act** where the act made the last entry — the commit whose script asked —
    /// and is a step of its own otherwise: the button's press that asked had moved nothing, or the
    /// person has gone on to something else (ADR 10106). A question an undo or a redo made a commit
    /// put again belongs to that commit, which is in the log, so its answer adds no step.
    ///
    /// **What was undone stays to be redone**, the step put in before it: an answer says yes to what
    /// was asked and nothing of what the person took back meanwhile (ADR 10146).
    pub(crate) fn keep_what_an_answer_did(&mut self, act: Option<u64>) {
        if act.is_some_and(|act| act == REPLAYED || self.made_the_last(act)) {
            self.keep_beside_as(true);
        } else if let Some(moved) = self.view.take_moved_fields() {
            // not a repair: a run past the most a view state keeps a record of has no act, and the
            //   answer's own is the nearest there is.
            self.step_between(moved, act.unwrap_or(self.beside.act));
        } else {
            self.keep_looks(false);
        }
    }

    /// The act that made the last of the log's first `entries`.
    pub(super) fn made_by(&self, entries: usize) -> u64 {
        entries
            .checked_sub(1)
            .and_then(|last| self.beside.acts.get(last))
            .copied()
            .unwrap_or(REPLAYED)
    }

    /// Whether `act` made the entry the cursor stands behind.
    fn made_the_last(&self, act: u64) -> bool {
        self.cursor
            .checked_sub(1)
            .and_then(|last| self.beside.acts.get(last))
            == Some(&act)
    }

    /// `moved` as an entry of its own, a new edit as any is: what was undone goes.
    fn step_of(&mut self, moved: pdf_model::view::MovedFields) {
        let looks = self.view.take_looks();
        let before = self.before(&Done::Acted);
        self.log_applied(Done::Acted, before);
        self.beside.moved.insert(self.cursor, moved);
        self.view.put_looks(&looks);
        self.keep_looks(true);
    }

    /// `moved` as an entry of its own, made by `act`, with what was undone still behind it.
    fn step_between(&mut self, moved: pdf_model::view::MovedFields, act: u64) {
        // An added page's objects take numbers an entry undone and redone would find taken.
        if moved.adds_pages() {
            self.step_of(moved);
            return;
        }
        self.past_moved();
        let undone = self.cursor.saturating_add(1);
        let behind = self.beside.moved.split_off(&undone);
        let looks_behind = self.beside.looks.split_off(&undone);
        self.log.insert(self.cursor, Done::Acted);
        self.beside.acts.insert(self.cursor, act);
        let before = self.before(&Done::Acted);
        let noted = self.noted(&Done::Acted, before);
        self.beside.noted.insert(self.cursor, noted);
        self.saves_past_go_on(self.cursor);
        self.cursor = undone;
        self.beside.moved.insert(self.cursor, moved);
        self.beside.moved.extend(
            behind
                .into_iter()
                .map(|(place, moved)| (place.saturating_add(1), moved)),
        );
        self.beside.looks.extend(
            looks_behind
                .into_iter()
                .map(|(place, looks)| (place.saturating_add(1), looks)),
        );
        self.keep_looks(true);
    }

    /// The act being carried out.
    pub(crate) const fn act(&self) -> u64 {
        self.beside.act
    }

    /// What follows is `act`'s: an answer goes on with the act that asked.
    pub(crate) const fn go_on_with(&mut self, act: u64) {
        self.beside.act = act;
        self.view.runs_for(act);
    }

    /// The act that turned the button `widget` in the command before this one, by giving its field a
    /// value: the click whose press this command is (ADR 10319).
    ///
    /// Only the command right before it. A person who turned a box from the keyboard and clicks it later
    /// has done two things.
    pub(crate) fn turned_just_now(&mut self, widget: ObjectId) -> Option<u64> {
        let act = self.value_given.take()?;
        let last = self.log.get(self.cursor.checked_sub(1)?)?;
        let Done::SetField { field, .. } = last else {
            return None;
        };
        let button = pdf_model::view::field_of_widget(&self.document, widget)
            .is_some_and(|(name, _)| name == *field);
        (button && act.saturating_add(1) == self.beside.act && self.made_the_last(act))
            .then_some(act)
    }

    /// Goes on with `act`, where what it logged is still the last thing done.
    pub(crate) fn go_on_where_it_stands(&mut self, act: Option<u64>) {
        if let Some(act) = act.filter(|act| self.made_the_last(*act)) {
            self.go_on_with(act);
        }
    }

    /// Ends the act being carried out: what comes after is another's.
    pub(crate) const fn end_the_act(&mut self) {
        self.beside.latest = self.beside.latest.saturating_add(1);
        self.go_on_with(self.beside.latest);
    }

    /// The field whose typing a value given to `field` ends: the one typed into last, where that is
    /// another and nothing has ended its typing since.
    pub(crate) fn typing_elsewhere(
        &self,
        field: &pdf_model::view::QualifiedName,
    ) -> Option<pdf_model::view::QualifiedName> {
        self.log
            .get(..self.cursor)?
            .iter()
            .rev()
            .find(|entry| entry.typed_into().is_some() || entry.ends_typing().is_some())
            .and_then(Done::typed_into)
            .filter(|typed| *typed != field)
            .cloned()
    }

    /// Whether an undo or a redo may stop with the log's cursor at `at` (ADR 7933).
    ///
    /// **Not inside a field's typing that a commit or an abandonment ended.** The typing and the entry
    /// that ends it are one step: an undo that removed [`Done::CommitField`] alone would leave the
    /// field typed and uncommitted while the focus is elsewhere, where no `/Bl` will commit it again,
    /// its format is gone, and every script write to it is refused as a write over a person's typing.
    /// Typing nothing has ended yet — the field the focus is in — keeps one step per entry, since the
    /// focus that will commit it is still there.
    ///
    /// What the document did meanwhile — the field's own `/U` script, an import that arrived — stands
    /// inside that typing and is undone with it, unless it ended the typing itself, as a reset of the
    /// field does (ADR 10106).
    pub(crate) fn steps_at(&self, at: usize) -> bool {
        let documents = |entry: &Done| matches!(entry, Done::Acted | Done::Import { .. });
        // Whether what stands beside the log at `place` leaves the typing into `field` going on.
        let goes_on = |place: usize, field: &pdf_model::view::QualifiedName| {
            self.beside
                .moved
                .get(&place)
                .is_none_or(|moved| moved.still_entered(field))
        };
        let (Some(before), Some(after)) = (self.log.get(..at), self.log.get(at..)) else {
            return true;
        };
        let Some((last, field)) = before
            .iter()
            .enumerate()
            .rfind(|(_, entry)| !documents(entry))
            .and_then(|(last, entry)| Some((last, entry.typed_into()?)))
        else {
            return true;
        };
        if !(last.saturating_add(1)..=at).all(|place| goes_on(place, field)) {
            return true;
        }
        for (entry, place) in after.iter().zip(at.saturating_add(1)..) {
            if entry.ends_typing() == Some(field) {
                return false;
            }
            let within = documents(entry) || entry.typed_into() == Some(field);
            if !within || !goes_on(place, field) {
                return true;
            }
        }
        true
    }

    /// Applies one entry of the log to the state the entries before it made.
    ///
    /// [`Self::replay`] applies each surviving entry in turn, and [`Self::commit`] applies the one
    /// it adds and no other, so a document's scripts run once for what a person did when they did
    /// it — Table 199's `/K` "shall be performed when the user modifies a character in a text
    /// field or combo box or modifies the selection in a scrollable list box", not again at every
    /// later edit — and run again only where an undo or a redo rebuilds the state (ADR 1787).
    ///
    /// Answers whether anything took it: a field's value may be one no widget of the field takes.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of entry, which read as the table they are"
    )]
    fn apply(&mut self, edit: &Done) -> bool {
        match edit {
            // An attach the log holds was accepted when it was made, and the name it was
            // refused for cannot have arrived since — the log is the only writer — so a
            // refusal here is not a case; `let _ =` says so rather than unwrapping.
            Done::Attach { filing } => {
                let _ = self.view.attach(&self.document, filing.clone());
            }
            Done::SetInformation { key, value } => {
                self.view
                    .state_information(pdf_model::metadata::stating::InfoEntry {
                        key: key.clone(),
                        value: value.clone(),
                    });
            }
            Done::TakeOutMetadata { name } => self.view.take_out_metadata(name.clone()),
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
                let took = self.view.set_field(&self.document, field, value);
                self.view.reach_read_only(level);
                return took > 0;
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
            Done::Redact { places, fill, .. } => {
                for (page, quads) in places {
                    self.view.add_redaction(&self.document, *page, *fill, quads);
                }
            }
            Done::DiscardRedactions => {
                self.view.discard_redactions();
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
            // A refusal was said when the edit was made ([`Self::page_work_refused`]).
            Done::Pages { pages, deed } => {
                let _ = self.view.do_to_pages(&self.document, pages, *deed);
                // A duplicate's objects are the document's from here on.
                self.restand();
            }
            Done::Comments { annotations, deed } => self.done_to_each(annotations, *deed),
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
            // The whole of the first is beside the entry (`Self::move_beside`); what the second takes
            // out is passed over by the replay that follows it (`Self::take_out`) and by every later
            // one.
            Done::Acted | Done::TakeOut { .. } => {}
        }
        true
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
    ///
    /// **Where a person has worked in the document already** — they allowed its scripts after filling
    /// a field — what those scripts set is a step after that work, so that an undo takes back the
    /// one and not both (ADR 10106), and what the person had undone is still there to redo.
    pub(crate) fn as_it_opens<T>(&mut self, opening: impl FnOnce(&mut Self) -> T) -> T {
        let clean = !self.dirty();
        let done = opening(self);
        if clean {
            self.view.mark_saved();
        }
        if self.cursor == 0 {
            self.keep_beside();
        } else if let Some(moved) = self.view.take_moved_fields() {
            self.step_between(moved, self.beside.act);
        } else {
            self.keep_looks(false);
        }
        done
    }

    /// Keeps the work of the bytes just made for the host to write, under the number answered. The
    /// unsaved mark stays until the host says they are on disk ([`Self::written`]).
    pub(crate) fn handing(&mut self) -> crate::SaveNumber {
        let save = self.mark.waiting.hand_over(self.view.work());
        self.save_point(Some(save));
        save
    }

    /// The host's word that the bytes of `save` are on disk, so the file holds the work they were
    /// made of, whatever has changed since and whatever was handed over since. A number of no save
    /// of this document that waits changes nothing (ADR 10548).
    pub(crate) fn written(&mut self, save: crate::SaveNumber) {
        if let Some(work) = self.mark.waiting.written(save) {
            self.view.mark_written(work);
            self.save_reached(save);
        }
    }

    /// The host's word that a file on disk holds everything this document does
    /// (`Command::OnDisk`), which is newer than any save it has not spoken of.
    pub(crate) fn on_disk(&mut self) {
        self.mark.waiting.forget();
        self.view.mark_saved();
        self.save_point(None);
    }

    /// Adds one resolved edit to the log and applies it.
    ///
    /// Answers whether anything took it, which is `false` for a value no widget of its field did.
    pub(crate) fn commit(&mut self, done: Done) -> bool {
        // The state is the replay of the log up to the cursor already — an undo or a redo replayed
        // it and every commit since applied its own entry — so the new entry is applied to it
        // alone (ADR 1787).
        self.keep_beside();
        let before = self.before(&done);
        let stood = self.standing_pages(Some(&done));
        let took = self.apply(&done);
        self.recount();
        self.follow_the_pages(stood);
        self.log_applied(done, before);
        // Of what is read, the pages this reaches go ([`Self::stale`] asks the state which).
        self.stale();
        took
    }

    /// Takes a line of the list out by itself with `done`, which [`Self::taking_out`] answered, as
    /// an entry an undo takes back (ADR 11257).
    pub(crate) fn take_out(&mut self, done: Done) {
        self.keep_beside();
        let before = self.before(&done);
        self.log_applied(done, before);
        self.replay();
    }

    /// Logs an edit the state already holds, as the last step an undo takes back.
    ///
    /// A new edit after an undo discards what was undone: the log is one sequence with a cursor,
    /// which is what makes a replay of its prefix the whole of the state.
    fn log_applied(&mut self, done: Done, before: Before) {
        self.past_moved();
        let noted = self.noted(&done, before);
        self.log.truncate(self.cursor);
        self.beside.noted.truncate(self.cursor);
        self.beside.noted.push(noted);
        self.forget_saves_past(self.cursor);
        self.beside.acts.truncate(self.cursor);
        let undone = self.cursor.saturating_add(1);
        self.beside.moved.split_off(&undone);
        // What stands though the entry before it is undone and gone stands behind the last one left.
        for mut looks in self.beside.looks.split_off(&undone).into_values() {
            looks.keep_what_stands();
            if !looks.is_empty() {
                self.beside
                    .looks
                    .entry(self.cursor)
                    .or_default()
                    .then(looks);
            }
        }
        self.log.push(done);
        self.cursor = self.log.len();
        self.beside.acts.push(self.beside.act);
        // What moved the fields is the entry itself, which a replay applies again, and so is what its
        // scripts said of how they look.
        let _ = self.view.take_moved_fields();
        let _ = self.view.take_looks();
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
        let done = Done::CommitField {
            field: field.to_owned(),
        };
        let before = self.before(&done);
        let committed = self.view.commit_field(&self.document, field);
        if committed == pdf_model::view::Committed::Nothing {
            return None;
        }
        self.log_applied(done, before);
        // The formatted value, a value put back and a recalculated total are all ink.
        self.stale();
        Some(committed)
    }

    /// Logs the annotations an import already placed (`Done::Import`), for
    /// [`Self::commit_field`]'s reason: the view holds them now, so the entry is logged without
    /// being applied a second time. The field values it stated are no part of what the entry
    /// applies, so they are kept beside it.
    pub(crate) fn log_import(&mut self, data: Arc<pdf_model::forms_data::FormsData>) {
        let moved = self.view.take_moved_fields();
        let looks = self.view.take_looks();
        let done = Done::Import { data };
        let before = self.before(&done);
        self.log_applied(done, before);
        if let Some(moved) = moved {
            self.beside.moved.insert(self.cursor, moved);
        }
        self.view.put_looks(&looks);
        self.keep_looks(true);
    }

    /// Abandons what was typed into one field since its last commit, and logs it where there was
    /// anything to abandon, answering whether there was (ADR 2756).
    pub(crate) fn abandon_field(&mut self, field: &pdf_model::view::QualifiedName) -> bool {
        self.keep_beside();
        let done = Done::AbandonField {
            field: field.to_owned(),
        };
        let before = self.before(&done);
        if !self.view.abandon_typing(&self.document, field) {
            return false;
        }
        self.log_applied(done, before);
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
