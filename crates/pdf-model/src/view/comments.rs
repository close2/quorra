//! What a commenting reader does to a thread: places ISO 32000-2 §12.5.6.4's note, answers an
//! annotation with Table 172's `/IRT`, and sets §12.5.6.3's state on one (`doc/todo/33` §4, ADR
//! 8069).
//!
//! Each is an [`Added`] text annotation, held in the edit log beside the immutable document and
//! written by [`ViewState::save`] as §7.5.6's incremental update — new objects appended and the
//! page's `/Annots` written again under its own number — so the producer's bytes stay in the file
//! byte for byte under what the person added. Table 166's `/M` and Table 172's `/T` are the
//! save's, from what a host stated, as for every other addition (ADRs 4175, 7989).
//!
//! **None of the three invents a mark beyond what the clause asks of an annotation a person
//! made**: a note is §12.5.6.4's icon, which the clause requires to be drawn "when closed", and a
//! reply or a state is shown together with what it answers rather than on its own, which is
//! §12.5.6.2's threading.

use std::collections::{HashMap, HashSet};

use pdf_syntax::{Allowance, Cut, Dictionary, Document, Name, Object, ObjectId, Site};

use super::{Added, ViewState};

/// One of ISO 32000-2 §12.5.6.3's states, Table 174, named by the state and carrying its model.
///
/// The table pairs each state with one model, so a state names its model and a pair the table
/// does not have cannot be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentState {
    /// `Marked` under the `Marked` model: "The annotation has been marked by the user."
    Marked,
    /// `Unmarked` under the `Marked` model: "The annotation has not been marked by the user (the
    /// default)."
    Unmarked,
    /// `Accepted` under the `Review` model: "The user agrees with the change."
    Accepted,
    /// `Rejected` under the `Review` model: "The user disagrees with the change."
    Rejected,
    /// `Cancelled` under the `Review` model: "The change has been cancelled."
    Cancelled,
    /// `Completed` under the `Review` model: "The change has been completed."
    Completed,
    /// Table 174's `None` under the `Review` model: "The user has indicated nothing about the
    /// change (the default)." Named for its description rather than its spelling, which is
    /// [`Self::state`]'s, so that the variant is never read as `Option::None`.
    NothingIndicated,
}

impl CommentState {
    /// Table 175's `/StateModel`, as Table 174 spells it.
    #[must_use]
    pub const fn model(self) -> &'static str {
        match self {
            Self::Marked | Self::Unmarked => "Marked",
            Self::Accepted
            | Self::Rejected
            | Self::Cancelled
            | Self::Completed
            | Self::NothingIndicated => "Review",
        }
    }

    /// Table 175's `/State`, as Table 174 spells it.
    #[must_use]
    pub const fn state(self) -> &'static str {
        match self {
            Self::Marked => "Marked",
            Self::Unmarked => "Unmarked",
            Self::Accepted => "Accepted",
            Self::Rejected => "Rejected",
            Self::Cancelled => "Cancelled",
            Self::Completed => "Completed",
            Self::NothingIndicated => "None",
        }
    }
}

/// Why [`ViewState::add_reply`] or [`ViewState::set_state`] declined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReplyRefusal {
    /// The object is no annotation any page of this document, or this viewing session, holds.
    ///
    /// Table 172's `/IRT`: "Both annotations shall be on the same page of the document", so a
    /// reply needs the page of what it answers.
    #[error(
        "the annotation answered is on no page of this document, and a reply shall be on the \
         same page as it (ISO 32000-2 §12.5.6.2, Table 172 /IRT)"
    )]
    NotOnAPage,
    /// The annotation answered is no markup annotation, or states no `/Rect` to place the reply
    /// at: `/IRT` is Table 172's, an entry of markup annotations, and a thread is theirs.
    #[error(
        "the annotation answered is not a markup annotation with a /Rect, and replies are \
         Table 172's (ISO 32000-2 §12.5.6.2)"
    )]
    NotMarkup,
    /// A state is set "for the specified user", and no author is set to specify.
    ///
    /// ISO 32000-2 §12.5.6.3: "The T entry … shall specify the user." The author is a host
    /// preference, empty by default (ADR 4175), so a state is refused, naming the preference,
    /// rather than written without the entry the clause requires.
    #[error(
        "a state change shall name its user in Table 172's /T (ISO 32000-2 §12.5.6.3), and no \
         annotation author is set — set the author preference to set a state"
    )]
    NoAuthor,
}

/// How far [`ViewState::set_state`] follows one user's earlier state changes before it stops:
/// `crate::popup`'s bound on a reply chain, for the same reason — a file writing a cycle
/// terminates, and the standard states no depth.
const MAX_STATE_CHAIN: usize = 64;

impl ViewState {
    /// Places ISO 32000-2 §12.5.6.4's text annotation — a "sticky note" — at a point on a page,
    /// with its window.
    ///
    /// > A text annotation represents a "sticky note" attached to a point in the PDF document.
    /// > When closed, the annotation shall appear as an icon; when open, it shall display a popup
    /// > window containing the text of the note
    ///
    /// `at` is the point in **default user space**, and it is the icon's upper-left corner, which
    /// is where `crate::annotation::anchored_icon` hangs every text icon from. Returns the note's
    /// object, or `None` for a point that is not finite or a page this document has not got.
    ///
    /// What is written, and why each entry:
    ///
    /// - Table 166's `/Rect`, the icon's square at the point. §12.5.6.4 gives the icon no size
    ///   and `crate::annotation::ICON_SIZE` is the size this program draws every text icon at,
    ///   so the rectangle states what is drawn.
    /// - Table 175's `/Name /Note`, the default written out, and Table 166's `/Contents`, the
    ///   text the window shows.
    /// - Table 172's `/Popup`, a §12.5.6.14 popup annotation whose Table 186 `/Parent` is the
    ///   note, at the rectangle `crate::popup::own_window` shows the window of a note stating
    ///   none: the window the save writes is the one the page already opened.
    /// - `/F 4`, Table 167's `Print` bit, for [`ViewState::add_markup`]'s reason. The clause
    ///   makes the icon behave "as if the `NoZoom` and `NoRotate` annotation flags … were
    ///   always set", so neither is written.
    ///
    /// The icon's appearance is constructed at the save, as every addition's is.
    pub fn add_note(
        &mut self,
        document: &Document,
        page: ObjectId,
        at: [f32; 2],
        text: &str,
    ) -> Option<ObjectId> {
        if !at.iter().all(|coordinate| coordinate.is_finite()) {
            return None;
        }
        let crop_box = self.page_named(document, page)?.crop_box;
        let size = crate::annotation::ICON_SIZE;
        let [x, y] = at;
        let rect = [x, y - size, x + size, y];
        let id = self.allocate(document);
        let window = self.allocate(document);
        let mut note = text_annotation(rect, Some(text));
        note.insert(
            Name::new(&b"Name"[..]),
            Object::Name(Name::new(&b"Note"[..])),
        );
        note.insert(Name::new(&b"Popup"[..]), Object::Reference(window));
        let mut popup = Dictionary::default();
        popup.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"Annot"[..])),
        );
        popup.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(&b"Popup"[..])),
        );
        popup.insert(
            Name::new(&b"Rect"[..]),
            rect_object(crate::popup::window_beside(rect, crop_box)),
        );
        popup.insert(Name::new(&b"Parent"[..]), Object::Reference(id));
        for (id, dict) in [(id, note), (window, popup)] {
            self.added.push(Added {
                id,
                page,
                dict,
                imported: false,
                retyped: false,
            });
        }
        Some(id)
    }

    /// Answers an annotation with a text annotation of its own: Table 172's `/IRT`, with `/RT`
    /// left at its default `R`. ISO 32000-2 §12.5.6.2, Table 172, on `/IRT`:
    ///
    /// > A reference to the annotation that this annotation is "in reply to." Both annotations
    /// > shall be on the same page of the document.
    ///
    /// The reply is placed on the page of what it answers, its icon's square at that annotation's
    /// upper-left corner, and it states **no `/Popup` of its own**: §12.5.6.2's "Interactive PDF
    /// processors shall not display replies to an annotation individually but together in the
    /// form of threaded comments" is what `crate::popup::popups` does with a reply that states
    /// none, folding it into the window of the thread it answers.
    ///
    /// Returns the reply's object. An annotation this session added may be answered as well as
    /// one the file states, since the log names both by object.
    ///
    /// # Errors
    ///
    /// [`ReplyRefusal::NotOnAPage`] where no page holds `to`, and [`ReplyRefusal::NotMarkup`]
    /// where it is no markup annotation with a rectangle.
    pub fn add_reply(
        &mut self,
        document: &Document,
        to: ObjectId,
        text: &str,
    ) -> Result<ObjectId, ReplyRefusal> {
        let (page, answered) = self.answerable(document, to)?;
        let mut reply = text_annotation(icon_at(answered), Some(text));
        reply.insert(Name::new(&b"IRT"[..]), Object::Reference(to));
        Ok(self.push_reply(document, page, reply))
    }

    /// Sets one of §12.5.6.3's states on an annotation, for the user the reader named themselves
    /// as.
    ///
    /// > State changes made by a user shall be indicated in a text annotation with the following
    /// > entries:
    /// >
    /// > - The T entry (see "Table 172 -Additional entries in an annotation dictionary specific to
    /// >   markup annotations") shall specify the user.
    ///
    /// — then `/IRT` to the original annotation, and Table 175's `/State` and `/StateModel`,
    /// both **text strings** by that table's type column. And the clause's last sentence decides
    /// what the reply answers when this user has set a state before:
    ///
    /// > Additional state changes shall be made by adding text annotations in reply to the
    /// > previous reply for a given user.
    ///
    /// So the chain of this user's earlier changes under the same model is followed from `to` —
    /// a reply whose `/IRT` is the last link, whose `/T` is this user and whose `/StateModel` is
    /// this state's — and the new reply answers its end. The two models are kept apart because a
    /// `Marked` state and a `Review` state are two different questions about one annotation.
    ///
    /// The reply carries no `/Contents`: the clause states the change in two entries and asks
    /// for no text, and any text here would be words this program chose.
    ///
    /// # Errors
    ///
    /// [`ReplyRefusal::NoAuthor`] where the reader has named nobody: the state is per user, so
    /// one written without `/T` would set it for no one. And [`Self::add_reply`]'s two.
    pub fn set_state(
        &mut self,
        document: &Document,
        to: ObjectId,
        state: CommentState,
    ) -> Result<ObjectId, ReplyRefusal> {
        let Some(author) = self.author.clone() else {
            return Err(ReplyRefusal::NoAuthor);
        };
        let (page, answered) = self.answerable(document, to)?;
        let previous = self.previous_state(document, page, to, &author, state.model());
        let mut reply = text_annotation(icon_at(answered), None);
        reply.insert(Name::new(&b"IRT"[..]), Object::Reference(previous));
        reply.insert(Name::new(&b"T"[..]), text_string(&author));
        reply.insert(Name::new(&b"StateModel"[..]), text_string(state.model()));
        reply.insert(Name::new(&b"State"[..]), text_string(state.state()));
        Ok(self.push_reply(document, page, reply))
    }

    /// Why [`Self::add_reply`] — or, with `state`, [`Self::set_state`] — would decline `to`,
    /// asked without adding anything: what a host's edit log says before it logs an entry that
    /// would do nothing.
    #[must_use]
    pub fn reply_refused(
        &self,
        document: &Document,
        to: ObjectId,
        state: bool,
    ) -> Option<ReplyRefusal> {
        if state && self.author.is_none() {
            return Some(ReplyRefusal::NoAuthor);
        }
        self.answerable(document, to).err()
    }

    /// The page `to` is on, and its Table 166 `/Rect` as this session shows it, where it is a
    /// markup annotation with a rectangle that a reply can answer.
    fn answerable(
        &self,
        document: &Document,
        to: ObjectId,
    ) -> Result<(ObjectId, [f32; 4]), ReplyRefusal> {
        // As shown, so a reply is placed by where the annotation it answers now is.
        let answered = self
            .dictionary_shown(document, to)
            .ok_or(ReplyRefusal::NotOnAPage)?;
        let page = match self.added.iter().find(|added| added.id == to) {
            Some(added) => added.page,
            None => self
                .page_holding(document, to)
                .ok_or(ReplyRefusal::NotOnAPage)?,
        };
        if !crate::submission::is_markup(document, &answered) {
            return Err(ReplyRefusal::NotMarkup);
        }
        let rect = crate::annotation::rectangle(document, &answered, "Rect")
            .ok_or(ReplyRefusal::NotMarkup)?;
        Ok((page, rect))
    }

    /// The page whose `/Annots` holds a reference to `annotation`, by a walk of the pages open.
    ///
    /// Table 166's `/P` is optional and a file's own may be wrong, so the array that *displays* the
    /// annotation is what decides its page. A walk, which a person's reply can afford and the
    /// launch path never pays.
    ///
    /// A page made of a template of this document holds none by it: what it lists are the
    /// template's own annotations, of which the save writes copies, so a change logged against one
    /// would be written onto the template (ADR 10337).
    fn page_holding(&self, document: &Document, annotation: ObjectId) -> Option<ObjectId> {
        let pages = self.pages_of(document);
        (0..pages.len()).find_map(|index| {
            let page = pages.get(index)?;
            let id = page.id.filter(|id| !self.pages.makes(*id))?;
            let annots = crate::annotation::page_annots(document, &page.dict);
            annots
                .as_array()?
                .iter()
                .any(|entry| entry.as_reference() == Some(annotation))
                .then_some(id)
        })
    }

    /// The end of `author`'s chain of state changes under `model` that starts at `to`, or `to`
    /// itself where they have made none ([`Self::set_state`]).
    fn previous_state(
        &self,
        document: &Document,
        page: ObjectId,
        to: ObjectId,
        author: &str,
        model: &str,
    ) -> ObjectId {
        let Some(page) = self.page_named(document, page) else {
            return to;
        };
        let seen = self.seen_on(document, &page);
        let text = |dict: &Dictionary, key: &str| {
            document
                .get_key(dict, key)
                .as_string()
                .map(pdf_syntax::text_string)
        };
        let mut end = to;
        for _ in 0..MAX_STATE_CHAIN {
            let next = seen.iter().rev().find(|(_, dict)| {
                dict.get("IRT").and_then(Object::as_reference) == Some(end)
                    && text(dict, "T").as_deref() == Some(author)
                    && text(dict, "StateModel").as_deref() == Some(model)
            });
            match next {
                Some((id, _)) if *id != end => end = *id,
                _ => break,
            }
        }
        end
    }

    /// Logs a reply on `page` under a number of its own, and answers the number.
    fn push_reply(&mut self, document: &Document, page: ObjectId, dict: Dictionary) -> ObjectId {
        let id = self.allocate(document);
        self.added.push(Added {
            id,
            page,
            dict,
            imported: false,
            retyped: false,
        });
        id
    }
}

/// The entries every text annotation this module writes shares: Table 166's `/Type`,
/// `/Subtype`, `/Rect` and `/F 4`, and `/Contents` where there is text.
fn text_annotation(rect: [f32; 4], text: Option<&str>) -> Dictionary {
    let mut dict = Dictionary::default();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Annot"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Text"[..])),
    );
    dict.insert(Name::new(&b"Rect"[..]), rect_object(rect));
    // Table 167 bit 3, `Print`.
    dict.insert(Name::new(&b"F"[..]), Object::Integer(4));
    if let Some(text) = text {
        dict.insert(
            Name::new(&b"Contents"[..]),
            super::writing::contents_string(text),
        );
    }
    dict
}

/// The icon's square a reply is given: at the upper-left corner of what it answers, the corner
/// `crate::annotation::anchored_icon` hangs a text icon from. A choice — Table 172 places a reply
/// on the same page and nowhere in particular on it — and the one that keeps a reply's icon with
/// the annotation it is about.
fn icon_at(rect: [f32; 4]) -> [f32; 4] {
    let left = rect[0].min(rect[2]);
    let top = rect[1].max(rect[3]);
    let size = crate::annotation::ICON_SIZE;
    [left, top - size, left + size, top]
}

/// §7.9.2's text string, as Table 175's `/State` and `/StateModel` and Table 172's `/T` are.
fn text_string(text: &str) -> Object {
    Object::String(pdf_syntax::text_string::encode_text_string(text).into())
}

/// A rectangle as Table 166 states one.
fn rect_object(rect: [f32; 4]) -> Object {
    Object::Array(
        rect.into_iter()
            .map(|edge| Object::Real(f64::from(edge)))
            .collect(),
    )
}

/// Why [`ViewState::remove_annotation`] or [`ViewState::move_annotation`] declined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RearrangeRefusal {
    /// The object is no annotation any page of this document, as this viewing session shows it,
    /// holds — never one, or one already deleted — or one a page made of a template shows, which is
    /// the template's.
    #[error(
        "the annotation is on no page of this document as it now stands, or is a template's own"
    )]
    NotOnAPage,
    /// A popup annotation is asked to go on its own. Table 186's `/Parent` makes it the window of
    /// another annotation, whose Table 172 `/Popup` would then name a deleted object; deleting the
    /// annotation it belongs to takes the window with it.
    #[error(
        "a popup annotation is the window of its parent (ISO 32000-2 §12.5.6.14, Table 186 \
         /Parent) — delete the annotation it belongs to"
    )]
    Popup,
    /// A widget annotation is its form field's (§12.5.6.19), and a field's place in §12.7.4's
    /// tree is the form's, so taking one away or moving it is an edit of the form and not this.
    #[error(
        "a widget annotation belongs to its form field (ISO 32000-2 §12.5.6.19), and the form \
         is not changed by deleting or moving one"
    )]
    Widget,
    /// The annotation files a file this session attached on the page: detaching the file takes
    /// both away, and deleting the annotation alone would leave the file filed under nothing.
    #[error("the annotation files a file attached this session — detach the file instead")]
    Filed,
    /// A move by a distance, or a resize to a rectangle, that is not a finite number.
    #[error("a move or a resize by a number that is not a finite number")]
    NotFinite,
    /// A colour for an annotation whose colours are in the drawing its producer made of it, and not in
    /// Table 166's `/C` alone.
    #[error("the annotation's colours are part of its own drawing")]
    ItsOwnDrawing,
    /// A resize to a rectangle with no width or no height, or of an annotation whose own
    /// rectangle has none: §12.5.5's Algorithm 8.1 scales the appearance by the ratio of the two,
    /// and a ratio to or from nothing is no scale (ADR 8166).
    #[error(
        "a resize to or from a rectangle with no width or no height (ISO 32000-2 §12.5.5, \
         Algorithm 8.1)"
    )]
    Degenerate,
}

/// Where a person put an annotation, as a map of the page's default user space onto itself:
/// `x' = scale[0]·x + by[0]` and `y' = scale[1]·y + by[1]`, each scale positive.
///
/// A move is the map whose scales are one (ADR 8126); a resize is the map that takes the
/// annotation's rectangle onto the new one (ADR 8166). Every entry that places the annotation goes
/// through it, so the coordinates a subtype states stay where its appearance, scaled by §12.5.5's
/// Algorithm 8.1 into the new `/Rect`, draws them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// The horizontal and vertical scale, each positive.
    pub scale: [f32; 2],
    /// The horizontal and vertical offset, after the scale.
    pub by: [f32; 2],
}

impl Placement {
    /// A translation by `by`.
    #[must_use]
    pub const fn translation(by: [f32; 2]) -> Self {
        Self {
            scale: [1.0, 1.0],
            by,
        }
    }

    /// The map that takes rectangle `from` onto rectangle `to`, each normalised
    /// `[x0, y0, x1, y1]`; `None` where either has no width or no height.
    #[must_use]
    pub fn between(from: [f32; 4], to: [f32; 4]) -> Option<Self> {
        let [fx0, fy0, fx1, fy1] = from;
        let [tx0, ty0, tx1, ty1] = to;
        let (from_width, from_height) = (fx1 - fx0, fy1 - fy0);
        let (to_width, to_height) = (tx1 - tx0, ty1 - ty0);
        if from_width <= 0.0 || from_height <= 0.0 || to_width <= 0.0 || to_height <= 0.0 {
            return None;
        }
        let scale = [to_width / from_width, to_height / from_height];
        Some(Self {
            scale,
            by: [tx0 - fx0 * scale[0], ty0 - fy0 * scale[1]],
        })
    }

    /// This map followed by `next`.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self {
            scale: [self.scale[0] * next.scale[0], self.scale[1] * next.scale[1]],
            by: [
                self.by[0] * next.scale[0] + next.by[0],
                self.by[1] * next.scale[1] + next.by[1],
            ],
        }
    }

    /// One coordinate through the map: `axis` 0 is horizontal, 1 vertical.
    fn apply(self, value: f64, axis: usize) -> f64 {
        let (scale, by) = if axis == 0 {
            (self.scale[0], self.by[0])
        } else {
            (self.scale[1], self.by[1])
        };
        value * f64::from(scale) + f64::from(by)
    }

    /// Whether the map changes a size, which is when Table 180's `/RD` scales with it.
    fn scales(self) -> bool {
        (self.scale[0] - 1.0).abs() > f32::EPSILON || (self.scale[1] - 1.0).abs() > f32::EPSILON
    }
}

/// The entries Table 166 and the subtype tables state in the page's default user space as
/// alternating horizontal and vertical coordinates, each moved with the annotation: Table 166's
/// `/Rect`, Tables 168, 179 and 195's `/QuadPoints`, Table 177's `/CL`, Table 178's `/L`, Table
/// 181's `/Vertices`, and Table 182's `/InkList` and `/Path`, whose elements are themselves arrays
/// of coordinates. Table 177's and Table 180's `/RD` are differences between two rectangles, which
/// a translation leaves as they are and a resize scales ([`placed`], ADRs 8126, 8166).
const PLACED: [&str; 7] = [
    "Rect",
    "QuadPoints",
    "CL",
    "L",
    "Vertices",
    "InkList",
    "Path",
];

/// How many coordinates one moved annotation is written out with, over all of [`PLACED`].
///
/// An `/InkList` names its strokes by reference, so a file of kilobytes can name one long stroke
/// often enough to write gigabytes; 2^20 is half a million points, far past what a hand draws
/// (ADR 9536).
const MAX_MOVED_COORDINATES: u64 = 1 << 20;

impl ViewState {
    /// Deletes an annotation from its page, with the popup that is its window and every reply in
    /// its thread, and answers every annotation that went.
    ///
    /// ISO 32000-2 §7.5.6 names deleting among what an update records:
    ///
    /// > The contents of a PDF file can be updated incrementally without rewriting the entire
    /// > file. When updating a PDF file incrementally, changes shall be appended to the end of the
    /// > file, leaving its original contents intact.
    ///
    /// so the save writes the page's `/Annots` without them and marks each one the file states
    /// free ([`ViewState::save`]), and the earlier revision keeps every byte of it. One this
    /// session added is simply forgotten.
    ///
    /// **The thread goes with it**: Table 172's `/IRT` makes a reply "in reply to" this annotation
    /// and Table 186's `/Parent` makes a popup its window, so each would otherwise name a deleted
    /// object — and §12.5.6.2 shows replies only "together in the form of threaded comments",
    /// which a deleted head leaves nowhere to show. A reply to a reply goes too, followed on this
    /// page alone, where Table 172 puts every annotation of a thread.
    ///
    /// **And its group goes with it**, whichever of the group was named (ADR 9912): §12.5.6.2 has
    /// an operation on any annotation in a group act "on the entire group".
    ///
    /// # Errors
    ///
    /// [`RearrangeRefusal`]: no page holds it, it is a popup or a widget, or it files a file
    /// attached this session.
    pub fn remove_annotation(
        &mut self,
        document: &Document,
        annotation: ObjectId,
    ) -> Result<Vec<ObjectId>, RearrangeRefusal> {
        let (page, gone) = self.removal(document, annotation)?;
        self.take_away(page, &gone);
        Ok(gone)
    }

    /// [`Self::remove_annotation`] for an annotation an import puts another in the place of: what
    /// replies to it goes, and its group stays, since the one that arrives under its name is what
    /// stands in the group (ADR 9912). The subordinates that named it as their primary are in
    /// [`Taking::staying`], for [`Self::regroup`] once the arriving annotation has its object.
    pub(super) fn replace_annotation(
        &mut self,
        document: &Document,
        annotation: ObjectId,
    ) -> Result<Taking, RearrangeRefusal> {
        let taking = self.replacing(document, annotation)?;
        self.take_away(taking.page, &taking.gone);
        Ok(taking)
    }

    /// Points each of `subordinates`, which are on the page, at `primary`, the annotation an import put
    /// in the place of the one they were subordinate to.
    ///
    /// ISO 32000-2 §12.5.6.2 has a subordinate's `/IRT` refer to the group's primary, and the one
    /// it referred to is no longer in the document (ADR 10034).
    pub(super) fn regroup(&mut self, subordinates: &[ObjectId], primary: ObjectId) {
        let mut stated: HashSet<ObjectId> = subordinates.iter().copied().collect();
        for added in &mut self.added {
            if stated.remove(&added.id) {
                answer(&mut added.dict, primary);
            }
        }
        self.regrouped
            .extend(stated.into_iter().map(|id| (id, primary)));
    }

    /// Forgets those of `gone` this session added and marks the others deleted from `page`.
    fn take_away(&mut self, page: ObjectId, gone: &[ObjectId]) {
        for id in gone {
            if let Some(at) = self.added.iter().position(|added| added.id == *id) {
                self.added.remove(at);
            } else {
                self.removed.insert(*id, page);
            }
            self.moved.remove(id);
            self.recoloured.remove(id);
            self.regrouped.remove(id);
            self.retyped.remove(id);
        }
    }

    /// What [`Self::remove_annotation`] would delete, and the page it is on, asked without deleting
    /// anything: what a host asks Table 167's bit 8 of, and what its edit log says before it logs
    /// an entry that would do nothing.
    ///
    /// # Errors
    ///
    /// [`Self::remove_annotation`]'s.
    pub fn removal(
        &self,
        document: &Document,
        annotation: ObjectId,
    ) -> Result<(ObjectId, Vec<ObjectId>), RearrangeRefusal> {
        self.taking(document, annotation, Reach::Group)
            .map(|taking| (taking.page, taking.gone))
    }

    /// What [`Self::replace_annotation`] would delete, asked without deleting anything.
    ///
    /// # Errors
    ///
    /// [`Self::remove_annotation`]'s.
    pub(super) fn replacing(
        &self,
        document: &Document,
        annotation: ObjectId,
    ) -> Result<Taking, RearrangeRefusal> {
        self.taking(document, annotation, Reach::Itself)
    }

    /// The page `annotation` is on and what a deletion of it, or of its group, takes along.
    fn taking(
        &self,
        document: &Document,
        annotation: ObjectId,
        reach: Reach,
    ) -> Result<Taking, RearrangeRefusal> {
        let (page, dict) = self.located(document, annotation)?;
        match subtype(document, &dict).as_deref() {
            Some(b"Popup") => return Err(RearrangeRefusal::Popup),
            Some(b"Widget") => return Err(RearrangeRefusal::Widget),
            _ => {}
        }
        let seen = self.seen_on_page(document, page);
        let (whole, subordinates) = match reach {
            Reach::Itself => (
                vec![annotation],
                subordinates_of(document, &seen, annotation),
            ),
            Reach::Group => (group_of(document, &seen, annotation), Vec::new()),
        };
        let gone = taken_along(document, &seen, whole, &subordinates);
        if gone
            .iter()
            .any(|id| self.filed.iter().any(|filed| filed.annotation == Some(*id)))
        {
            return Err(RearrangeRefusal::Filed);
        }
        let taken: HashSet<ObjectId> = gone.iter().copied().collect();
        let staying = subordinates
            .into_iter()
            .filter(|id| !taken.contains(id))
            .collect();
        Ok(Taking {
            page,
            gone,
            staying,
        })
    }

    /// The annotations of the page `page` names, as this session shows them.
    fn seen_on_page(&self, document: &Document, page: ObjectId) -> Vec<(ObjectId, Dictionary)> {
        self.page_named(document, page)
            .map_or_default(|page| self.seen_on(document, &page))
    }

    /// Moves an annotation by `by`, in the page's default user space: Table 166's `/Rect` and every
    /// other entry that places it (`/QuadPoints`, `/Vertices` and the rest ADR 8126 lists), with its
    /// appearance as it was.
    ///
    /// A translation leaves the rectangle's size as it was, so §12.5.5's Algorithm 8.1 maps the
    /// appearance's bounding box onto the moved rectangle by the same scale as before and the
    /// annotation looks as it did, where it now is: the stored `/AP` is kept rather than
    /// constructed again. Table 167's bit 8 is what may forbid it, asked by the host
    /// ([`crate::restriction::locked_in_place`]). A popup may be moved on its own, which is moving
    /// its window; a markup annotation's window stays where its `/Rect` puts it.
    ///
    /// Every annotation of its group moves by the same distance, §12.5.6.2 having a movement of any
    /// of them act "on the entire group" (ADR 9912).
    ///
    /// # Errors
    ///
    /// [`RearrangeRefusal::NotOnAPage`], [`RearrangeRefusal::Widget`] and
    /// [`RearrangeRefusal::NotFinite`].
    pub fn move_annotation(
        &mut self,
        document: &Document,
        annotation: ObjectId,
        by: [f32; 2],
    ) -> Result<(), RearrangeRefusal> {
        if let Some(refused) = self.move_refused(document, annotation, by) {
            return Err(refused);
        }
        self.place_group(document, annotation, Placement::translation(by));
        Ok(())
    }

    /// [`Self::place`] for `annotation` and every other of its group.
    fn place_group(&mut self, document: &Document, annotation: ObjectId, step: Placement) {
        let seen = self
            .located(document, annotation)
            .map_or_default(|(page, _)| self.seen_on_page(document, page));
        for member in group_of(document, &seen, annotation) {
            self.place(document, member, step);
        }
    }

    /// Composes `step` onto where `annotation` already is: an added annotation's dictionary is
    /// placed in `added`, a file's annotation's map is kept in `moved`.
    fn place(&mut self, document: &Document, annotation: ObjectId, step: Placement) {
        if let Some(added) = self.added.iter_mut().find(|added| added.id == annotation) {
            added.dict = placed(document, &added.dict, step);
            added.retyped = true;
        } else {
            let total = self
                .moved
                .entry(annotation)
                .or_insert(Placement::translation([0.0, 0.0]));
            *total = total.then(step);
        }
    }

    /// Resizes an annotation to the rectangle `to`, in the page's default user space, keeping its
    /// appearance stream: Table 166's `/Rect` becomes `to`, and every other entry that places it
    /// goes through the same map (ADR 8166).
    ///
    /// ISO 32000-2 §12.5.5's Algorithm 8.1 is what draws the kept stream there: "\[a] matrix A
    /// shall be computed that scales and translates the transformed appearance box to align with
    /// the edges of the annotation's rectangle". The producer's marks are drawn into the new
    /// rectangle by the appearance's own `/Matrix` and `/BBox`, and nothing is constructed. Table
    /// 167's bit 8 gates it as it gates a move ([`crate::restriction::locked_in_place`]); a widget
    /// is refused, its place being its form's.
    ///
    /// The others of its group go through the map that takes this one's rectangle to `to`, so the
    /// group is scaled as one drawing and keeps its proportions. §12.5.6.2 has the operation act
    /// "on the entire group" and does not say what a size given to one member makes of the others;
    /// this is the choice (ADR 9912).
    ///
    /// # Errors
    ///
    /// [`RearrangeRefusal::NotOnAPage`], [`RearrangeRefusal::Widget`],
    /// [`RearrangeRefusal::NotFinite`] and [`RearrangeRefusal::Degenerate`].
    pub fn resize_annotation(
        &mut self,
        document: &Document,
        annotation: ObjectId,
        to: [f32; 4],
    ) -> Result<(), RearrangeRefusal> {
        let step = self.resizing(document, annotation, to)?;
        self.place_group(document, annotation, step);
        Ok(())
    }

    /// Gives an annotation another colour: Table 166's `/C`, which colours the mark itself on the
    /// four text markups of §12.5.6.10 and the icon of a note.
    ///
    /// Those five are the ones whose whole look their own entries state, so the appearance stream a
    /// producer made in the old colour goes, and the mark is drawn from its entries as one made here is
    /// (ADR 11380). Every other keeps its drawing and with it its colours.
    ///
    /// # Errors
    ///
    /// [`Self::recolour_refused`]'s.
    pub fn recolour(
        &mut self,
        document: &Document,
        annotation: ObjectId,
        colour: [f32; 3],
    ) -> Result<(), RearrangeRefusal> {
        if let Some(refused) = self.recolour_refused(document, annotation) {
            return Err(refused);
        }
        if let Some(added) = self.added.iter_mut().find(|added| added.id == annotation) {
            coloured(&mut added.dict, colour);
            added.retyped = true;
        } else {
            self.recoloured.insert(annotation, colour);
        }
        Ok(())
    }

    /// Why [`Self::recolour`] would decline, asked without changing anything.
    #[must_use]
    pub fn recolour_refused(
        &self,
        document: &Document,
        annotation: ObjectId,
    ) -> Option<RearrangeRefusal> {
        match self.located(document, annotation) {
            Err(refused) => Some(refused),
            Ok((_, dict)) => (!matches!(
                subtype(document, &dict).as_deref(),
                Some(b"Highlight" | b"Underline" | b"Squiggly" | b"StrikeOut" | b"Text")
            ))
            .then_some(RearrangeRefusal::ItsOwnDrawing),
        }
    }

    /// Has these annotations, and no others, drawn pale on the screen: those a search of the comments
    /// left out. It changes nothing a save writes. Whether that is another set than before.
    pub fn draw_pale(&mut self, annotations: std::collections::BTreeSet<ObjectId>) -> bool {
        let another = self.pale != annotations;
        self.pale = annotations;
        another
    }

    /// Whether `annotation` is drawn pale.
    pub(crate) fn is_pale(&self, annotation: ObjectId) -> bool {
        self.pale.contains(&annotation)
    }

    /// The map [`Self::resize_annotation`] would compose, asked without resizing anything: what a
    /// host asks before it logs an entry, and Table 167's bit 8 after.
    ///
    /// # Errors
    ///
    /// [`Self::resize_annotation`]'s.
    pub fn resizing(
        &self,
        document: &Document,
        annotation: ObjectId,
        to: [f32; 4],
    ) -> Result<Placement, RearrangeRefusal> {
        if !to.iter().all(|coordinate| coordinate.is_finite()) {
            return Err(RearrangeRefusal::NotFinite);
        }
        let (_, dict) = self.located(document, annotation)?;
        if subtype(document, &dict).as_deref() == Some(b"Widget") {
            return Err(RearrangeRefusal::Widget);
        }
        let shown = self
            .as_shown(document, Some(annotation), &dict)
            .ok_or(RearrangeRefusal::NotOnAPage)?;
        let from = crate::annotation::rectangle(document, &shown, "Rect")
            .ok_or(RearrangeRefusal::Degenerate)?;
        // §7.9.5's rectangle, which a host's two corners need not be in order.
        let to = [
            to[0].min(to[2]),
            to[1].min(to[3]),
            to[0].max(to[2]),
            to[1].max(to[3]),
        ];
        Placement::between(from, to).ok_or(RearrangeRefusal::Degenerate)
    }

    /// Why [`Self::move_annotation`] would decline, asked without moving anything.
    #[must_use]
    pub fn move_refused(
        &self,
        document: &Document,
        annotation: ObjectId,
        by: [f32; 2],
    ) -> Option<RearrangeRefusal> {
        if !by.iter().all(|distance| distance.is_finite()) {
            return Some(RearrangeRefusal::NotFinite);
        }
        match self.located(document, annotation) {
            Err(refused) => Some(refused),
            Ok((_, dict)) if subtype(document, &dict).as_deref() == Some(b"Widget") => {
                Some(RearrangeRefusal::Widget)
            }
            Ok(_) => None,
        }
    }

    /// Whether Table 167's bit 8 is set on `annotation` as this session shows it: the file's own
    /// `/F` under an import's change, or an added annotation's.
    #[must_use]
    pub fn annotation_locked_in_place(&self, document: &Document, annotation: ObjectId) -> bool {
        let dict = match self.added.iter().find(|added| added.id == annotation) {
            Some(added) => added.dict.clone(),
            None => match document.value_of(annotation).as_dict() {
                Some(dict) => dict.clone(),
                None => return false,
            },
        };
        crate::annotation::locked(document, &dict, self.annotation(annotation))
    }

    /// Every annotation the file states that a person deleted, with the page that held it.
    pub fn removed(&self) -> impl Iterator<Item = (ObjectId, ObjectId)> + '_ {
        self.removed.iter().map(|(id, page)| (*id, *page))
    }

    /// Where a person moved or resized an annotation the file states, where they did.
    #[must_use]
    pub fn placement(&self, annotation: ObjectId) -> Option<Placement> {
        self.moved.get(&annotation).copied()
    }

    /// Forgets every deletion, every move and every new primary of an annotation the file states:
    /// the fourth of the clears a replay starts from, beside [`Self::clear_all_additions`].
    pub fn clear_all_rearrangements(&mut self) {
        self.removed.clear();
        self.moved.clear();
        self.recoloured.clear();
        self.regrouped.clear();
    }

    /// One of the page's annotations as this session shows it: `None` where a person deleted it,
    /// moved where they moved it, and with the primary an import gave its group. What every reader of the page's annotations as a person sees
    /// them goes through, so that a deleted one is neither drawn nor pressed.
    pub(crate) fn as_shown<'a>(
        &self,
        document: &Document,
        annotation: Option<ObjectId>,
        dict: &'a Dictionary,
    ) -> Option<std::borrow::Cow<'a, Dictionary>> {
        let Some(id) = annotation else {
            return Some(std::borrow::Cow::Borrowed(dict));
        };
        if self.removed.contains_key(&id) {
            return None;
        }
        let mut shown = match self.moved.get(&id) {
            Some(map) => std::borrow::Cow::Owned(placed(document, dict, *map)),
            None => std::borrow::Cow::Borrowed(dict),
        };
        if let Some(primary) = self.regrouped.get(&id) {
            answer(shown.to_mut(), *primary);
        }
        if let Some(colour) = self.recoloured.get(&id) {
            coloured(shown.to_mut(), *colour);
        }
        Some(shown)
    }

    /// One annotation named by its object, as this session shows it: the dictionary of one a person
    /// added, [`Self::as_shown`] of one the file states, and `None` for one they deleted or an
    /// object that is no dictionary. [`Self::as_shown`] for a reader that holds no dictionary.
    pub(crate) fn dictionary_shown(
        &self,
        document: &Document,
        annotation: ObjectId,
    ) -> Option<Dictionary> {
        if let Some(added) = self.added.iter().find(|added| added.id == annotation) {
            return Some(added.dict.clone());
        }
        let stated = document.value_of(annotation);
        self.as_shown(document, Some(annotation), stated.as_dict()?)
            .map(std::borrow::Cow::into_owned)
    }

    /// Whether a person deleted `annotation`, which the file states, in this session.
    #[must_use]
    pub fn is_removed(&self, annotation: ObjectId) -> bool {
        self.removed.contains_key(&annotation)
    }

    /// The page an annotation is on and its dictionary, as this session shows it.
    fn located(
        &self,
        document: &Document,
        annotation: ObjectId,
    ) -> Result<(ObjectId, Dictionary), RearrangeRefusal> {
        if let Some(added) = self.added.iter().find(|added| added.id == annotation) {
            return Ok((added.page, added.dict.clone()));
        }
        if self.removed.contains_key(&annotation) {
            return Err(RearrangeRefusal::NotOnAPage);
        }
        let page = self
            .page_holding(document, annotation)
            .ok_or(RearrangeRefusal::NotOnAPage)?;
        let dict = document
            .value_of(annotation)
            .as_dict()
            .cloned()
            .ok_or(RearrangeRefusal::NotOnAPage)?;
        Ok((page, dict))
    }
}

/// What a deletion, or a replacement, does to the page it is on.
pub(super) struct Taking {
    /// The page.
    page: ObjectId,
    /// The annotations that go, the one named first.
    pub(super) gone: Vec<ObjectId>,
    /// The subordinates of the annotation a replacement takes away, which stay in its group.
    pub(super) staying: Vec<ObjectId>,
}

/// Has the annotation `dict` states answer `to`: Table 172's `/IRT`, its `/RT` left as it is.
pub(super) fn answer(dict: &mut Dictionary, to: ObjectId) {
    dict.insert(Name::new(&b"IRT"[..]), Object::Reference(to));
}

/// Gives the annotation `dict` states `colour`, and takes out the appearance made in another.
pub(super) fn coloured(dict: &mut Dictionary, colour: [f32; 3]) {
    dict.insert(
        Name::new(&b"C"[..]),
        Object::Array(
            colour
                .into_iter()
                // not a repair: a colour the person chose, bounded to the unit interval.
                .map(|value| Object::Real(f64::from(value.clamp(0.0, 1.0))))
                .collect(),
        ),
    );
    dict.remove("AP");
    dict.remove("AS");
}

/// How much of a group a deletion is of.
#[derive(Clone, Copy)]
enum Reach {
    /// The annotation alone, with what answers it.
    Itself,
    /// Every annotation of its group, with what answers any of them.
    Group,
}

/// `annotation` first, and every other annotation of `seen` in its group.
///
/// ISO 32000-2 §12.5.6.2:
///
/// > The group consists of a primary annotation, which shall not have an IRT entry, and one or
/// > more subordinate annotations, which shall have an IRT entry that refers to the primary
/// > annotation and an RT entry whose value is Group .
///
/// and
///
/// > Operations that manipulate any annotation in a group, such as movement, cut, and copy, shall
/// > be treated by interactive PDF processors as acting on the entire group.
///
/// A file whose subordinate refers to another subordinate has written one chain where the clause
/// has one primary, and the chain is followed as the one group it states. A reply — `/RT` of `R`,
/// or none, which is `R` — is in no group by it, and neither is an annotation that is no markup
/// annotation: both entries are Table 172's, which states them for those alone, so a widget that
/// writes them is neither moved nor deleted with a comment. The page is read once and each link
/// followed at most twice.
fn group_of(
    document: &Document,
    seen: &[(ObjectId, Dictionary)],
    annotation: ObjectId,
) -> Vec<ObjectId> {
    let on_the_page: HashSet<ObjectId> = seen
        .iter()
        .filter(|(_, dict)| crate::submission::is_markup(document, dict))
        .map(|(id, _)| *id)
        .collect();
    let mut grouped: HashMap<ObjectId, Vec<ObjectId>> = HashMap::new();
    for (id, dict) in seen {
        let Some(with) = dict
            .get("IRT")
            .and_then(Object::as_reference)
            .filter(|with| on_the_page.contains(with) && on_the_page.contains(id))
        else {
            continue;
        };
        if is_subordinate(document, dict) {
            grouped.entry(with).or_default().push(*id);
            grouped.entry(*id).or_default().push(with);
        }
    }
    followed(vec![annotation], grouped)
}

/// Whether an annotation's `/IRT` puts it in a group rather than in a thread: Table 172's `/RT` of
/// `Group`, its default being `R`.
fn is_subordinate(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "RT")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Group")
}

/// The markup annotations of `seen` that name `primary` as the primary annotation of their group.
fn subordinates_of(
    document: &Document,
    seen: &[(ObjectId, Dictionary)],
    primary: ObjectId,
) -> Vec<ObjectId> {
    seen.iter()
        .filter(|(id, dict)| {
            *id != primary
                && dict.get("IRT").and_then(Object::as_reference) == Some(primary)
                && is_subordinate(document, dict)
                && crate::submission::is_markup(document, dict)
        })
        .map(|(id, _)| *id)
        .collect()
}

/// `whole`, and every annotation of `seen` a deletion of it takes along, each once: the markup
/// annotations whose `/IRT` names one already taken, those whose `/Parent` does, and those one
/// already taken names as its `/Popup`.
///
/// The `/IRT` of one in `staying` is not followed: it says which group the annotation is in, and
/// that group stays though its primary is replaced (ADR 10034).
///
/// The page is read once into an index of what each annotation takes, and the index is followed
/// from `whole`, so the work is one step for each of those three entries however the thread is
/// ordered in `/Annots`; a thread that goes round ends where it returns to one taken (ADR 9539).
fn taken_along(
    document: &Document,
    seen: &[(ObjectId, Dictionary)],
    whole: Vec<ObjectId>,
    staying: &[ObjectId],
) -> Vec<ObjectId> {
    let staying: HashSet<ObjectId> = staying.iter().copied().collect();
    let on_the_page: HashSet<ObjectId> = seen.iter().map(|(id, _)| *id).collect();
    let mut followers: HashMap<ObjectId, Vec<ObjectId>> = HashMap::new();
    for (id, dict) in seen {
        let named = |key: &str| dict.get(key).and_then(Object::as_reference);
        let answers = named("IRT")
            .filter(|_| crate::submission::is_markup(document, dict) && !staying.contains(id));
        for owner in [answers, named("Parent")].into_iter().flatten() {
            followers.entry(owner).or_default().push(*id);
        }
        if let Some(window) = named("Popup").filter(|window| on_the_page.contains(window)) {
            followers.entry(*id).or_default().push(window);
        }
    }
    followed(whole, followers)
}

/// `from`, and everything `links` leads to from it, each once and in the order met.
fn followed(from: Vec<ObjectId>, mut links: HashMap<ObjectId, Vec<ObjectId>>) -> Vec<ObjectId> {
    let mut met: HashSet<ObjectId> = from.iter().copied().collect();
    let mut order = from;
    let mut at = 0_usize;
    while let Some(id) = order.get(at).copied() {
        at = at.saturating_add(1);
        for next in links.remove(&id).into_iter().flatten() {
            if met.insert(next) {
                order.push(next);
            }
        }
    }
    order
}

/// Table 166's `/Subtype`, as its bytes.
fn subtype(document: &Document, dict: &Dictionary) -> Option<Vec<u8>> {
    document
        .get_key(dict, "Subtype")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

/// `dict` with every entry [`PLACED`] names put through `map`, each resolved and written direct,
/// and Table 180's `/RD` scaled where the map changes a size.
///
/// A coordinate that is not a number is kept as it is: the map has nothing to say of it, and the
/// reader that draws the entry says what it makes of it.
///
/// An entry that would take the whole past [`MAX_MOVED_COORDINATES`] is carried as it is stated,
/// and the cut is recorded on `document`.
pub(crate) fn placed(document: &Document, dict: &Dictionary, map: Placement) -> Dictionary {
    let mut out = dict.clone();
    let mut allowance = Allowance::new(&crate::repair::MOVED_COORDINATES, MAX_MOVED_COORDINATES);
    for key in PLACED {
        let Object::Array(entries) = document.get_key(dict, key) else {
            continue;
        };
        match placed_geometry(document, &entries, map, &mut allowance) {
            Ok(moved) => {
                out.insert(Name::new(key.as_bytes()), moved);
            }
            Err(cut) => document.record_cut(cut),
        }
    }
    // Tables 177 and 180's `/RD`: "the differences in default user space between the left, top,
    // right, and bottom coordinates of Rect and those of" the inner rectangle — distances, which a
    // translation leaves and a scale scales, horizontal ones by the horizontal scale.
    if map.scales()
        && let Some(differences) = document.get_key(dict, "RD").as_array()
        && differences.len() == 4
    {
        let scaled: Option<Vec<Object>> = differences
            .iter()
            .enumerate()
            .map(|(at, entry)| {
                let scale = if at % 2 == 0 {
                    map.scale[0]
                } else {
                    map.scale[1]
                };
                document
                    .resolve(entry)
                    .as_number()
                    .map(|number| Object::Real(number * f64::from(scale)))
            })
            .collect();
        if let Some(scaled) = scaled {
            out.insert(Name::new(&b"RD"[..]), Object::Array(scaled.into()));
        }
    }
    out
}

/// One entry of [`PLACED`] put through `map`: an array of alternating coordinates, or an array of
/// such arrays.
///
/// Two levels are what the tables state — Table 185's `/InkList` is "\[a]n array of n arrays, each
/// representing a stroked path", and Table 181's `/Path` has the same shape — so nothing here
/// recurses, and what a file puts below the second level is carried as it stands
/// ([`placed_coordinate`]). An array may hold itself, and is then followed those two levels and no
/// further (ADR 9536).
///
/// # Errors
///
/// The [`Cut`] of `allowance`, charged with each array's length before the array is read.
fn placed_geometry(
    document: &Document,
    entries: &[Object],
    map: Placement,
    allowance: &mut Allowance,
) -> Result<Object, Cut> {
    charge_entries(allowance, entries)?;
    entries
        .iter()
        .enumerate()
        .map(|(at, stated)| match document.resolve(stated) {
            Object::Array(path) => {
                charge_entries(allowance, &path)?;
                Ok(Object::Array(
                    path.iter()
                        .enumerate()
                        .map(|(at, stated)| {
                            placed_coordinate(&document.resolve(stated), stated, at, map)
                        })
                        .collect(),
                ))
            }
            resolved => Ok(placed_coordinate(&resolved, stated, at, map)),
        })
        .collect::<Result<_, _>>()
        .map(Object::Array)
}

/// The entry at `at` of an array of alternating coordinates, put through `map` where it is a
/// number and carried as the file states it where it is anything else.
fn placed_coordinate(resolved: &Object, stated: &Object, at: usize, map: Placement) -> Object {
    resolved.as_number().map_or_else(
        || stated.clone(),
        |number| Object::Real(map.apply(number, at % 2)),
    )
}

/// Charges `allowance` with the entries of one array.
fn charge_entries(allowance: &mut Allowance, entries: &[Object]) -> Result<(), Cut> {
    // not a repair: a count of an array already read, which saturates rather than wraps.
    allowance.charge(
        u64::try_from(entries.len()).unwrap_or(u64::MAX),
        Site::WholeFile,
    )
}
