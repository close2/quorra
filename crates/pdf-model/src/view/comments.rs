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

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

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
        let pages = crate::Pages::new(document);
        let crop_box = pages
            .index_of(page)
            .and_then(|index| pages.get(index))?
            .crop_box;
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

    /// The page `to` is on, and its Table 166 `/Rect`, where it is a markup annotation with a
    /// rectangle that a reply can answer.
    fn answerable(
        &self,
        document: &Document,
        to: ObjectId,
    ) -> Result<(ObjectId, [f32; 4]), ReplyRefusal> {
        let (page, answered) = if let Some(added) = self.added.iter().find(|added| added.id == to) {
            (added.page, added.dict.clone())
        } else {
            let page = page_holding(document, to).ok_or(ReplyRefusal::NotOnAPage)?;
            let dict = document
                .get(to)
                .as_dict()
                .cloned()
                .ok_or(ReplyRefusal::NotOnAPage)?;
            (page, dict)
        };
        if !crate::submission::is_markup(document, &answered) {
            return Err(ReplyRefusal::NotMarkup);
        }
        let rect = crate::annotation::rectangle(document, &answered, "Rect")
            .ok_or(ReplyRefusal::NotMarkup)?;
        Ok((page, rect))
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
        let pages = crate::Pages::new(document);
        let Some(page) = pages.index_of(page).and_then(|index| pages.get(index)) else {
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

/// The page whose `/Annots` holds a reference to `annotation`, by a walk of the page tree.
///
/// Table 166's `/P` is optional and a file's own may be wrong, so the array that *displays* the
/// annotation is what decides its page. A walk, which a person's reply can afford and the launch
/// path never pays.
fn page_holding(document: &Document, annotation: ObjectId) -> Option<ObjectId> {
    let pages = crate::Pages::new(document);
    (0..pages.len()).find_map(|index| {
        let page = pages.get(index)?;
        let annots = crate::annotation::page_annots(document, &page.dict);
        annots
            .as_array()?
            .iter()
            .any(|entry| entry.as_reference() == Some(annotation))
            .then_some(page.id)?
    })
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
