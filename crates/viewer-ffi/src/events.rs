//! An owned batch of events, and the accessors a C caller reads it with.
//!
//! **Owned, and that is the whole design.** [`viewer_core::Viewer::handle`] returns an iterator
//! that borrows the viewer; a C caller holding one and calling back in is `&mut Viewer` held
//! twice, which nothing on this side of the boundary would notice. So a command drains its events
//! into a `Vec` before the entry point returns, the viewer's borrow ends there, and re-entrancy
//! stops being a rule anybody has to keep.
//!
//! Everything in this module is safe Rust. [`crate::abi`] is the only place that turns an index
//! and a pointer into a call on one of these.

use pdf_model::navigation::{Dimension, Direction, Motion, Style};
use viewer_core::{Event, Extraction, RenderRequest};

use crate::kinds::{
    AlertButtonKind, AlertButtonsKind, AlertIconKind, EventKind, MethodKind, PrintScalingKind,
    PurposeKind, ScriptQuestionKind, ScriptTextKind,
};
use crate::status::Status;

/// What a step of a document-wide search reported, flattened for C.
///
/// The Rust event carries an `Option`, which C has not got, so `found` is what says whether
/// `page`, `from` and `to` mean anything — the same shape `quorra_frame_info` already uses for a
/// frame that is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Searched {
    /// Whether this step found an occurrence.
    pub found: bool,
    /// The zero-based page it is on, where `found`.
    pub page: usize,
    /// The first byte of the page's readback it covers, where `found`.
    pub from: usize,
    /// One past the last, where `found`.
    pub to: usize,
    /// How many pages are still to be read before the search has an answer.
    pub remaining: usize,
    /// Whether the scan came round to the beginning of the document.
    pub wrapped: bool,
}

/// Everything one command produced.
#[derive(Debug)]
pub struct Events {
    /// In the order the viewer produced them, which is the order they must be acted on.
    events: Vec<Event>,
}

impl Events {
    /// Takes what a command produced.
    #[must_use]
    pub fn new(events: Vec<Event>) -> Self {
        Self { events }
    }

    /// These, and then what a later command produced: one batch for a call that sends two
    /// (ADR 2290).
    #[must_use]
    pub(crate) fn followed_by(mut self, later: Self) -> Self {
        self.events.extend(later.events);
        self
    }

    /// How many there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether there are none, which is what a command that changed nothing produces.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Which kind the event at `index` is.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such event.
    pub fn kind(&self, index: usize) -> Result<EventKind, Status> {
        self.events
            .get(index)
            .map(EventKind::of)
            .ok_or(Status::OutOfRange)
    }

    /// The field a [`viewer_core::Event::ListOpens`] at `index` names, as the field tree links its
    /// name; `None` for every other event and past the end. `quorra_events_describe` writes it
    /// from here, so that a deep field's name is never made whole (ADR 4933).
    #[must_use]
    pub fn field_name(&self, index: usize) -> Option<&pdf_model::view::QualifiedName> {
        match self.events.get(index)? {
            Event::ListOpens { field, .. } => Some(field),
            _ => None,
        }
    }

    /// One sentence about the event at `index`, whatever kind it is.
    ///
    /// **The half of this ABI that answers "a variant added later".** A C caller switching on a
    /// kind it does not know can still print this, so an event added to `viewer-core` after the
    /// caller was compiled is *logged* rather than dropped in silence — which is trap 5 in the
    /// only form C leaves available. Every arm says something specific, because a sentence
    /// reading "an event" would be the silence with extra steps.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such event.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per variant of `viewer_core::Event`, and the count is that enum's. \
                  Splitting it would hide the property it rests on: a message added to that crate \
                  fails to compile here until somebody words it for a C caller"
    )]
    pub fn describe(&self, index: usize) -> Result<String, Status> {
        let event = self.events.get(index).ok_or(Status::OutOfRange)?;
        Ok(match event {
            Event::Opened { document, pages } => {
                format!("document {} opened, {pages} page(s)", document.0)
            }
            Event::OpenFailed { document, reason } => {
                format!("document {} could not be opened: {reason}", document.0)
            }
            Event::PasswordRequired { document } => {
                format!(
                    "document {} needs a password (ISO 32000-2 §7.6.4.1)",
                    document.0
                )
            }
            Event::RecipientRequired { document } => {
                format!(
                    "document {} is encrypted to recipients and needs a certificate and key that \
                     is one (ISO 32000-2 §7.6.5.1)",
                    document.0
                )
            }
            Event::Closed(document) => format!("document {} closed", document.0),
            Event::PageChanged {
                index, label, of, ..
            } => match label {
                Some(label) => {
                    format!("page {} of {of}, labelled {label}", index.saturating_add(1))
                }
                None => format!("page {} of {of}", index.saturating_add(1)),
            },
            Event::NeedsRender(request) => format!(
                "page {} needs rasterising at {}x{}",
                request.page.saturating_add(1),
                request.target.width,
                request.target.height
            ),
            Event::Damage(rect) => format!(
                "the viewport changed within [{}, {}, {}, {}]",
                rect.min.x, rect.min.y, rect.max.x, rect.max.y
            ),
            Event::OpenUri { uri, .. } => format!("a link asks for {uri}"),
            Event::Submit { submission, .. } => format!(
                "the form asks for {} field(s) to be sent to {} (ISO 32000-2 §12.7.6.2)",
                submission.fields, submission.url
            ),
            Event::NeedsFile { name, purpose, .. } => {
                format!("the document asks for the file {name:?} ({purpose:?})")
            }
            Event::Transition { transition, .. } => {
                format!(
                    "the page change {:?} is asked for (ISO 32000-2 §12.4.4)",
                    transition.style
                )
            }
            Event::Dirty { dirty, .. } => {
                if *dirty {
                    "the document differs from the file it was opened from".to_owned()
                } else {
                    "the document matches the file it was opened from".to_owned()
                }
            }
            Event::Saved { bytes, .. } => format!("the saved file is {} byte(s)", bytes.len()),
            Event::Appended { update, .. } => format!(
                "the update to append is {} byte(s), after the document's own {}",
                update.section.len(),
                update.prefix.length
            ),
            Event::FreshCopyOffered {
                refusal, carried, ..
            } => {
                let question = viewer_host::saving::fresh_copy_question(refusal, *carried);
                format!(
                    "{refusal}; quorra_save_fresh_copy writes a whole copy under the document's own \
                     handler instead ({}), and quorra_save_fresh_copy_revision6 one at revision 6 \
                     ({})",
                    question.carried, question.revision6
                )
            }
            Event::FreshCopy { bytes, .. } => {
                format!("the whole copy is {} byte(s)", bytes.len())
            }
            Event::Searched {
                found,
                remaining,
                wrapped,
                ..
            } => match found {
                Some(found) => format!(
                    "a search found an occurrence on page {}{}",
                    found.page.saturating_add(1),
                    if *wrapped {
                        ", after coming round to the beginning"
                    } else {
                        ""
                    }
                ),
                None if *remaining == 0 => "a search found nothing in the document".to_owned(),
                None => format!("a search has {remaining} page(s) left to read"),
            },
            Event::Extracted {
                asked,
                name,
                bytes,
                fragment,
                ..
            } => extracted(*asked, name, bytes, fragment.as_deref()),
            // The three sentences `CLAUDE.md`'s four restriction levels reach a C caller as.
            // They differ in one clause — what became of the operation — so they are one arm
            // and the clause is the argument (ADR 0814).
            Event::Refused {
                operation, notes, ..
            } => restricted(*operation, notes, "was refused"),
            Event::Asking {
                operation, notes, ..
            } => restricted(*operation, notes, "is waiting on quorra_answer"),
            Event::Warned {
                operation, notes, ..
            } => restricted(*operation, notes, "was done and warned about"),
            Event::Copied {
                logical,
                page_order,
                ..
            } => format!(
                "{} character(s) copied, in {}",
                logical.as_ref().unwrap_or(page_order).chars().count(),
                if logical.is_some() {
                    "the document's reading order (ISO 32000-2 §14.8.2.5's logical content order)"
                } else {
                    "page content order"
                }
            ),
            // The field's name and nothing else, so that a caller displays that field's list
            // (ADR 2791).
            Event::ListOpens { field, .. } => field.to_string(),
            Event::Printing { pages, .. } => {
                format!("printing, over {pages} page(s), until quorra_print_finish")
            }
            Event::AskingToRunScripts {
                script, first_line, ..
            } => format!("{script} is waiting to run: {first_line}"),
            Event::ScriptAsking { question, .. } => {
                format!("a script asks: {}", script_question_text(question))
            }
            Event::ScriptQuestionWithdrawn { .. } => {
                "a script's question is withdrawn: its wait ran out".to_owned()
            }
            Event::Beep { sound, .. } => format!("a script asks for the {} sound", sound.name()),
            Event::Media {
                content_type,
                media,
                ..
            } => format!(
                "a media clip is handed over for a player: {}{} (ISO 32000-2 §13.2.4.2); \
                 starting one is this machine's decision",
                content_type
                    .as_deref()
                    .map_or_else(String::new, |kind| format!("{kind}, ")),
                media.describe()
            ),
            Event::OperateMedia {
                annotation,
                operation,
                ..
            } => format!(
                "a rendition action asks to {} the rendition associated with the screen \
                 annotation {} {} R (ISO 32000-2 §12.6.4.14, Table 218's /OP {}); a clip handed \
                 to a player is that player's to {}",
                operation.verb(),
                annotation.number,
                annotation.generation,
                operation.op(),
                operation.verb()
            ),
            Event::Poster { annotation, .. } => format!(
                "the movie annotation {} {} R shows a poster retrieved from its movie file (ISO \
                 32000-2 §13.4, Table 306's /Poster true); the movie file is the event's bytes",
                annotation.number, annotation.generation
            ),
            Event::Console { request, .. } => {
                viewer_host::script_timers::console("the document", *request)
            }
            Event::Archiving { bytes, asked, .. } => format!(
                "{} bytes converted to {} under the profile {:?}; quorra_archived says how it went",
                bytes.len(),
                asked.target,
                asked.profile
            ),
            Event::SignaturePoliciesPublished { policies, .. } => format!(
                "a signature names its policy's published copy at {} (ETSI EN 319 122-1 clause \
                 5.2.9.2, under §12.8.3.4.4); fetching it is this machine's decision",
                policies
                    .iter()
                    .map(|policy| format!("{} (policy {})", policy.url, policy.identifier))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Event::AttachmentsChanged { document } => format!(
                "the files of document {} or of its page in view changed; read the panel again",
                document.0
            ),
            Event::ReachedElsewhere { into, link, .. } => {
                format!("{} opens as document {}", link.file.name(), into.0)
            }
            Event::PagesRearranged { document, .. } => format!(
                "the pages of document {} changed; read the outline and the pages again",
                document.0
            ),
            Event::HeldInPlace { by, .. } => viewer_host::past::held(*by, &[]),
            Event::PassedNoEdit { .. } => {
                "the undo or the redo crossed no edit of the person's".to_owned()
            }
            Event::LayersChanged { document } => {
                format!(
                    "the layers of document {} changed; read the panel again",
                    document.0
                )
            }
            Event::Reported { page, notes, .. } => match page {
                Some(page) => format!("page {}: {}", page.saturating_add(1), notes.join(" ")),
                None => notes.join(" "),
            },
        })
    }

    /// [`Event::Opened`]: the document's identity and how many pages it has.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such event, [`Status::WrongKind`] where it is
    /// not this one — never zeroes, because zero is a page count.
    pub fn opened(&self, index: usize) -> Result<(u64, usize), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Opened { document, pages } => Ok((document.0, *pages)),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::PageChanged`]: the zero-based index and how many pages there are.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn page_changed(&self, index: usize) -> Result<(usize, usize), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::PageChanged { index, of, .. } => Ok((*index, *of)),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::PageChanged`]'s section: the title of §12.3.3's outline item the page falls under,
    /// or `None` where it falls under none or the outline was not yet read when it was announced.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn page_section(&self, index: usize) -> Result<Option<&str>, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::PageChanged { section, .. } => Ok(section.as_deref()),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Searched`]: what a step of a document-wide search found, and what is left.
    ///
    /// Four numbers rather than a struct, because C has no `Option`: `found` says whether the
    /// first two mean anything, `remaining` says whether to pump again, and the page and the
    /// range are the occurrence — which is by then the selection.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn searched(&self, index: usize) -> Result<Searched, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Searched {
                found,
                remaining,
                wrapped,
                ..
            } => Ok(Searched {
                found: found.is_some(),
                page: found.map_or(0, |found| found.page),
                from: found.map_or(0, |found| found.range.0),
                to: found.map_or(0, |found| found.range.1),
                remaining: *remaining,
                wrapped: *wrapped,
            }),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::NeedsRender`]: the request, copied out so the caller may keep it.
    ///
    /// Cloned rather than lent, and the clone is cheap by construction: [`RenderRequest`] holds
    /// the display list behind an `Arc`, which is what lets a zoom re-rasterise without
    /// re-interpreting and what lets this handle go to another thread.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn render_request(&self, index: usize) -> Result<RenderRequest, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::NeedsRender(request) => Ok(request.clone()),
            _ => Err(Status::WrongKind),
        }
    }

    /// Which document the event at `index` is about.
    ///
    /// **Exhaustive over [`Event`] with no catch-all**, which is what makes it worth having as one
    /// accessor rather than a field on every other: fifteen of the sixteen kinds name a document,
    /// and the sixteenth is [`Event::Damage`], which is about the *viewport*. A message added to
    /// `viewer-core` fails to compile here until somebody says which of the two it is.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where there is no such event; [`Status::WrongKind`] for
    /// [`Event::Damage`], which names no document.
    pub fn document(&self, index: usize) -> Result<u64, Status> {
        Ok(match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Opened { document, .. }
            | Event::OpenFailed { document, .. }
            | Event::PasswordRequired { document }
            | Event::RecipientRequired { document }
            | Event::Closed(document)
            | Event::PageChanged { document, .. }
            | Event::OpenUri { document, .. }
            | Event::NeedsFile { document, .. }
            | Event::Transition { document, .. }
            | Event::Dirty { document, .. }
            | Event::Saved { document, .. }
            | Event::Appended { document, .. }
            | Event::FreshCopyOffered { document, .. }
            | Event::FreshCopy { document, .. }
            | Event::Extracted { document, .. }
            | Event::Refused { document, .. }
            | Event::Reported { document, .. }
            | Event::Searched { document, .. }
            | Event::Asking { document, .. }
            | Event::Warned { document, .. }
            | Event::AttachmentsChanged { document }
            | Event::LayersChanged { document }
            | Event::PassedNoEdit { document }
            | Event::PagesRearranged { document, .. }
            | Event::ReachedElsewhere { document, .. }
            | Event::HeldInPlace { document, .. }
            | Event::Submit { document, .. }
            | Event::Copied { document, .. }
            | Event::Printing { document, .. }
            | Event::AskingToRunScripts { document, .. }
            | Event::ScriptAsking { document, .. }
            | Event::ScriptQuestionWithdrawn { document }
            | Event::Beep { document, .. }
            | Event::Console { document, .. }
            | Event::Media { document, .. }
            | Event::OperateMedia { document, .. }
            | Event::Poster { document, .. }
            | Event::Archiving { document, .. }
            | Event::ListOpens { document, .. }
            | Event::SignaturePoliciesPublished { document, .. } => document.0,
            Event::NeedsRender(request) => request.document.0,
            Event::Damage(_) => return Err(Status::WrongKind),
        })
    }

    /// Which save an [`Event::Saved`], an [`Event::Appended`] or an [`Event::FreshCopy`] hands over
    /// (ADR 10548).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn save(&self, index: usize) -> Result<u64, Status> {
        self.events
            .get(index)
            .ok_or(Status::OutOfRange)?
            .save()
            .map(viewer_core::SaveNumber::get)
            .ok_or(Status::WrongKind)
    }

    /// [`Event::Appended`]: how many bytes of the document's own file the update's follow, which is
    /// the whole of it (ADR 10158).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn appended_after(&self, index: usize) -> Result<usize, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Appended { update, .. } => Ok(update.prefix.length),
            _ => Err(Status::WrongKind),
        }
    }

    /// The bytes of an [`Event::Saved`], what an [`Event::Appended`] appends, the bytes of an
    /// [`Event::FreshCopy`], an [`Event::Extracted`], an embedded [`Event::Media`] clip, an
    /// [`Event::Poster`]'s movie file, or the body of an [`Event::Submit`] (ADR 2060).
    ///
    /// **One accessor for every kind that carries bytes, and that is the point rather than a
    /// shortcut.** `doc/todo/30`
    /// named this as wanting "a byte-buffer accessor rather than a string one": both events carry a
    /// `Vec<u8>` that is a *file*, and a file is not text — §7.5.6's update is a PDF and an
    /// embedded one may be anything at all, so passing either through the NUL-terminated idiom
    /// `quorra_events_describe` uses would truncate it at the first zero byte.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`], and
    /// [`Status::NotTheDocument`] for a [`Event::Saved`] whose bytes were kept back
    /// ([`crate::Session`]); a file that is saved is never empty.
    pub fn bytes(&self, index: usize) -> Result<&[u8], Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Saved { bytes, .. } if bytes.is_empty() => Err(Status::NotTheDocument),
            Event::Appended { update, .. } => Ok(&update.section),
            Event::Saved { bytes, .. }
            | Event::FreshCopy { bytes, .. }
            | Event::Extracted { bytes, .. }
            | Event::Media {
                media: viewer_core::Media::Embedded { bytes, .. },
                ..
            } => Ok(bytes),
            Event::Poster { movie, .. } => Ok(movie),
            Event::Submit { submission, .. } => Ok(&submission.body),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::SignaturePoliciesPublished`]: the published copies its signatures name, in the
    /// event's order (ADR 1738).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn policies(
        &self,
        index: usize,
    ) -> Result<&[pdf_signature::policy::PublishedPolicy], Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::SignaturePoliciesPublished { policies, .. } => Ok(policies),
            _ => Err(Status::WrongKind),
        }
    }

    /// Which document a [`Event::SignaturePoliciesPublished`] is about, and its published copy
    /// `policy`: what `quorra_policy_copy` hands on with a caller's copy, so that a C caller names
    /// a policy by the event that listed it and never by a value it rebuilt (ADR 3169).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for an event or a policy the list does not hold, or
    /// [`Status::WrongKind`] for another kind of event.
    pub fn published(
        &self,
        index: usize,
        policy: usize,
    ) -> Result<
        (
            viewer_core::DocumentId,
            &pdf_signature::policy::PublishedPolicy,
        ),
        Status,
    > {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::SignaturePoliciesPublished { document, policies } => policies
                .get(policy)
                .map(|named| (*document, named))
                .ok_or(Status::OutOfRange),
            _ => Err(Status::WrongKind),
        }
    }

    /// A copy of policy `policy`'s document that a caller fetched itself, bound against the digest
    /// its signer signed: whether it is the signer's and a PDF to open beside, and the sentence
    /// that says so — `viewer_host::policy`'s, word for word as the three windows say it (ADR
    /// 1753).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for an event or a policy the list does not hold, or
    /// [`Status::WrongKind`] for another kind of event.
    pub fn policy_bound(
        &self,
        index: usize,
        policy: usize,
        copy: Vec<u8>,
    ) -> Result<(bool, String), Status> {
        let named = self
            .policies(index)?
            .get(policy)
            .ok_or(Status::OutOfRange)?;
        Ok(
            match viewer_host::policy::signature_policy_handed(named, copy) {
                viewer_host::submit::Reply::Document { note, .. } => (true, note.into_words()),
                viewer_host::submit::Reply::Say(note)
                | viewer_host::submit::Reply::Import { note, .. } => (false, note.into_words()),
                // The copy is already in hand, so no address was resolved and none can stop it;
                // the arm is the enum's completeness, said as what it would mean.
                viewer_host::submit::Reply::Ask(unreached) => (
                    false,
                    unreached
                        .declined("the copy was not fetched from it")
                        .into_words(),
                ),
            },
        )
    }

    /// [`Event::Extracted`]: the file's name, and whether a person asked for it.
    ///
    /// The second is §O.2.1's distinction and not decoration: a URI's `ef` parameter extracts a
    /// file that nobody pressed anything for, and the annex says "a PDF processor may choose to
    /// prompt the user or even prevent opening of the file" for exactly that case (ADR 0310). A
    /// caller writing bytes to disk needs to know which of the two it has.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn extracted(&self, index: usize) -> Result<(&str, bool), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Extracted { name, asked, .. } => {
                Ok((name.as_str(), matches!(asked, Extraction::Asked)))
            }
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Copied`]: the text, and whether it is in §14.8.2.5's logical content order.
    ///
    /// One string rather than two, because a clipboard takes one: the core answers both orders
    /// and the choice between them is [`viewer_host::copied`]'s, called here rather than restated,
    /// so that three hosts and a C caller make it once (ADR 0519). The flag is what a caller tells
    /// a person.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`]; [`Status::NoAnswer`]
    /// where the copy carries no text, which the core does not send.
    pub fn copied(&self, index: usize) -> Result<(String, bool), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Copied {
                logical,
                page_order,
                ..
            } => viewer_host::copied(logical.clone(), page_order)
                .map(|copied| {
                    let logical = copied.order == viewer_host::ContentOrder::Logical;
                    (copied.text, logical)
                })
                .ok_or(Status::NoAnswer),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::OpenUri`]: the resolved URI a §12.6.4.8 link asks for.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn open_uri(&self, index: usize) -> Result<&str, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::OpenUri { uri, .. } => Ok(uri.as_str()),
            _ => Err(Status::WrongKind),
        }
    }

    /// Which question an [`Event::NeedsFile`], [`Event::Asking`], [`Event::AskingToRunScripts`] or
    /// [`Event::ScriptAsking`] is, which tells apart two files that stood under one document's name
    /// (ADR 9837).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`], or [`Status::WrongKind`] for an event that asks nothing.
    pub fn question(&self, index: usize) -> Result<u64, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::NeedsFile { number, .. }
            | Event::Asking { number, .. }
            | Event::AskingToRunScripts { number, .. }
            | Event::ScriptAsking { number, .. } => Ok(number.get()),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::NeedsFile`]: what the bytes are wanted for, and the document's own words for the
    /// file.
    ///
    /// **A name and not a path.** Resolving it — or refusing to — is the caller's decision, for
    /// rule 2's reason: a document naming a file is a document asking this machine for something.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn needs_file(&self, index: usize) -> Result<(PurposeKind, &str), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::NeedsFile { purpose, name, .. } => {
                Ok((PurposeKind::of(*purpose), name.as_str()))
            }
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::NeedsFile`]: whether the file opens beside the document that asked for it.
    ///
    /// Table 203's and Table 204's `/NewWindow true`, and `false` for every other purpose, so a
    /// caller asking a person whether to open the file can say where it would open (ADR 1335).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn needs_file_beside(&self, index: usize) -> Result<bool, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::NeedsFile { beside, .. } => Ok(*beside),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Damage`]: the part of the viewport that no longer shows what it should.
    ///
    /// `[x0, y0, x1, y1]` in device pixels. A bound on what changed rather than a promise that
    /// everything inside it did.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn damage(&self, index: usize) -> Result<[f32; 4], Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Damage(rect) => Ok([rect.min.x, rect.min.y, rect.max.x, rect.max.y]),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Dirty`]: whether the document now differs from the file it was opened from.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn dirty(&self, index: usize) -> Result<bool, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Dirty { dirty, .. } => Ok(*dirty),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Printing`]: how many pages the job has, and what Table 22 bit 12 left of it.
    ///
    /// `true` is [`viewer_core::Fidelity::Degraded`] — §7.6.4.2's bit 12 is clear and this reader
    /// obeys it, so the job is "limited to a low- level representation of the appearance". A
    /// caller draws its pages at the floor and offers no destination that writes a document
    /// (ADR 1203).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn printing(&self, index: usize) -> Result<(usize, bool), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Printing {
                pages, fidelity, ..
            } => Ok((*pages, *fidelity == viewer_core::Fidelity::Degraded)),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Printing`]'s `scaling_held`, and the scaling a caller's dialogue keeps where it
    /// holds (ADR 2908).
    ///
    /// §12.2, Table 147's `/Enforce` names preferences "that shall not be overridden by subsequent
    /// selections in the application user interface", and the reader's level has said whether to
    /// obey it. The scaling held is `/PrintScaling`'s one value Table 148 lets `/Enforce` name — the
    /// name may appear there only where Table 147's entry states a valid value other than
    /// `AppDefault`, and Table 147's valid values are `None` and `AppDefault` — so a held print keeps `None`, which
    /// `quorra_preference`'s `QUORRA_PREF_PRINT_SCALING` answers for the same document. Where
    /// nothing is held the answer is `AppDefault`: the caller's own default, and the reader's
    /// choice.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn printing_scaling(&self, index: usize) -> Result<(bool, PrintScalingKind), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Printing { scaling_held, .. } => Ok((
                *scaling_held,
                if *scaling_held {
                    PrintScalingKind::NoScaling
                } else {
                    PrintScalingKind::AppDefault
                },
            )),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Transition`]: Table 164's numbers, without the style.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn transition(&self, index: usize) -> Result<TransitionNumbers, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Transition { transition, .. } => Ok(TransitionNumbers {
                seconds: transition.duration,
                vertical: matches!(transition.dimension, Dimension::Vertical),
                outward: matches!(transition.motion, Motion::Outward),
                directed: matches!(transition.direction, Direction::Degrees(_)),
                degrees: match transition.direction {
                    Direction::Degrees(degrees) => degrees,
                    Direction::None => 0.0,
                },
                scale: transition.scale,
                opaque: transition.opaque,
            }),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Transition`]: Table 164's `/S`, as the table spells it.
    ///
    /// **A name rather than a number this ABI invented**, unlike every other enumeration here, and
    /// the reason is in the entry: `/S` *is* a name in the file, and Table 164's thirteenth case is
    /// `pdf_model::navigation::Style::Unrecognised` — "\[a] name Table 164 does not define, kept as
    /// the file wrote it". A number would have had to lose that one, and losing it is exactly what
    /// ADR 0230 refuses: a caller that cannot animate an unknown style falls back to the table's
    /// own default and can say which style it could not play.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`].
    pub fn transition_style(&self, index: usize) -> Result<String, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Transition { transition, .. } => Ok(style_name(&transition.style)),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Submit`]'s request: how it is sent, how many fields its body names, where to, and
    /// the media type to put on the body (ADR 2060).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn submit(&self, index: usize) -> Result<(MethodKind, usize, &str, &str), Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Submit { submission, .. } => Ok((
                MethodKind::of(submission.method),
                submission.fields,
                &submission.url,
                &submission.media_type,
            )),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::Submit`]'s owed sentences: what the action asked for that its composition does
    /// not do, one each, which a host prints beside the request (ADR 2072).
    ///
    /// The same sentences reach [`Event::Reported`] prefixed with the button that submitted; these
    /// are the request's own, for a caller that shows a submission before it is sent.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn submit_owed(&self, index: usize) -> Result<&[String], Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::Submit { submission, .. } => Ok(&submission.owed),
            _ => Err(Status::WrongKind),
        }
    }

    /// [`Event::ScriptAsking`]'s question, in Adobe's numbers: which of the two it is, an
    /// alert's icon, its buttons and the button a dialogue closed without a press answers with,
    /// and whether a response's entry is a password's. What does not apply is `None`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`].
    pub fn script_question(&self, index: usize) -> Result<ScriptQuestionNumbers, Status> {
        match self.events.get(index).ok_or(Status::OutOfRange)? {
            Event::ScriptAsking { question, .. } => Ok(ScriptQuestionNumbers::of(question)),
            _ => Err(Status::WrongKind),
        }
    }

    /// One of [`Event::ScriptAsking`]'s strings.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] or [`Status::WrongKind`], as [`Self::opened`]; [`Status::NoAnswer`]
    /// for a title or a label the script did not give, and for a default or a label asked of an
    /// alert, which has neither.
    pub fn script_text(&self, index: usize, part: ScriptTextKind) -> Result<&str, Status> {
        let Event::ScriptAsking { question, .. } =
            self.events.get(index).ok_or(Status::OutOfRange)?
        else {
            return Err(Status::WrongKind);
        };
        script_part(question, part).ok_or(Status::NoAnswer)
    }
}

/// One of a script question's strings, `None` for a title or a label the script did not give and
/// for a default or a label asked of an alert — what `quorra_event_script_text` and
/// `quorra_owed_script_text` both copy.
pub(crate) fn script_part(
    question: &viewer_core::ScriptQuestion,
    part: ScriptTextKind,
) -> Option<&str> {
    match (question, part) {
        (_, ScriptTextKind::Message) => Some(script_question_text(question)),
        (
            viewer_core::ScriptQuestion::Alert { title, .. }
            | viewer_core::ScriptQuestion::Response { title, .. },
            ScriptTextKind::Title,
        ) => title.as_deref(),
        (viewer_core::ScriptQuestion::Response { default, .. }, ScriptTextKind::Default) => {
            Some(default.as_str())
        }
        (viewer_core::ScriptQuestion::Response { label, .. }, ScriptTextKind::Label) => {
            label.as_deref()
        }
        (
            viewer_core::ScriptQuestion::Alert { .. },
            ScriptTextKind::Default | ScriptTextKind::Label,
        ) => None,
    }
}

/// What `quorra_event_script_question` writes, as numbers: [`Events::script_question`]'s answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptQuestionNumbers {
    /// `app.alert` or `app.response`.
    pub kind: ScriptQuestionKind,
    /// An alert's `nIcon`.
    pub icon: Option<AlertIconKind>,
    /// An alert's `nType`.
    pub buttons: Option<AlertButtonsKind>,
    /// The button an alert closed without a press answers with (ADR 1628's choice).
    pub dismissed: Option<AlertButtonKind>,
    /// Whether a response's entry is a password's.
    pub password: bool,
}

impl ScriptQuestionNumbers {
    /// A question's numbers, in Adobe's own (ADR 2060 decision 5).
    #[must_use]
    pub fn of(question: &viewer_core::ScriptQuestion) -> Self {
        match question {
            viewer_core::ScriptQuestion::Alert { icon, buttons, .. } => Self {
                kind: ScriptQuestionKind::Alert,
                icon: Some(AlertIconKind::of(*icon)),
                buttons: Some(AlertButtonsKind::of(*buttons)),
                dismissed: Some(AlertButtonKind::of(buttons.dismissed())),
                password: false,
            },
            viewer_core::ScriptQuestion::Response { password, .. } => Self {
                kind: ScriptQuestionKind::Response,
                icon: None,
                buttons: None,
                dismissed: None,
                password: *password,
            },
        }
    }
}

/// Table 164's numbers for one transition, flattened for C.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per entry Table 164 states, which is what the table is. Folding them into \
              enums would invent a taxonomy the standard does not have and would make a reader \
              look up which of this crate's names /Dm went into — the reason \
              `pdf_model::form::TextControl` gives for the same shape"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionNumbers {
    /// `/D`, the effect's own length in seconds. Zero for `R`, whose row says "the D entry shall
    /// be ignored".
    pub seconds: f32,
    /// `/Dm`: `V` rather than the default `H`.
    pub vertical: bool,
    /// `/M`: `O` rather than the default `I`.
    pub outward: bool,
    /// Whether `/Di` states an angle at all, as against the name `None`.
    pub directed: bool,
    /// `/Di` in degrees counterclockwise from a left-to-right direction, where `directed`.
    ///
    /// The table's own warning, worth carrying: the angle "differs from the page object's Rotate
    /// entry, which is measured clockwise from the top".
    pub degrees: f32,
    /// `/SS`, the scale a `Fly` starts or ends at.
    pub scale: f32,
    /// `/B`, whether a `Fly`'s flown-in area is rectangular and opaque.
    pub opaque: bool,
}

/// A script's question as `quorra_events_describe` words it: the message or the question asked.
fn script_question_text(question: &viewer_core::ScriptQuestion) -> &str {
    match question {
        viewer_core::ScriptQuestion::Alert { message, .. } => message,
        viewer_core::ScriptQuestion::Response { question, .. } => question,
    }
}

/// Table 164's own spelling of a style.
fn style_name(style: &Style) -> String {
    match style {
        Style::Split => "Split".to_owned(),
        Style::Blinds => "Blinds".to_owned(),
        Style::Box => "Box".to_owned(),
        Style::Wipe => "Wipe".to_owned(),
        Style::Dissolve => "Dissolve".to_owned(),
        Style::Glitter => "Glitter".to_owned(),
        Style::Replace => "R".to_owned(),
        Style::Fly => "Fly".to_owned(),
        Style::Push => "Push".to_owned(),
        Style::Cover => "Cover".to_owned(),
        Style::Uncover => "Uncover".to_owned(),
        Style::Fade => "Fade".to_owned(),
        Style::Unrecognised(name) => String::from_utf8_lossy(name.as_bytes()).into_owned(),
    }
}

/// [`Events::describe`]'s sentence for [`Event::Extracted`], which is its longest.
///
/// The provenance is in the sentence as well as in `quorra_event_extracted`'s answer, because a
/// caller that only prints what it is told is owed it too. §O.2.1 is why it matters: a URI naming a file is not a person asking for one, and a caller
/// writing bytes to disk needs to know which it has (ADR 0310).
fn extracted(asked: Extraction, name: &str, bytes: &[u8], fragment: Option<&str>) -> String {
    format!(
        "the embedded file {name:?} is {} byte(s), asked for by {}{}",
        bytes.len(),
        match asked {
            Extraction::Asked => "a person",
            Extraction::Fragment => "the URI's fragment",
            Extraction::Activated => {
                "a click on an annotation, which offers it and asks for no copy on disk"
            }
        },
        // §O.2.1's remaining parameters, **said rather than answered**: they reach a Rust host
        // as `Event::Extracted`'s `fragment` and this ABI has no accessor for them, so a C
        // caller cannot yet open the file at the place the URI named. Trap 5 — named here at
        // runtime rather than passed over in silence, and an entry point is what it needs
        // (ADR 0431).
        match fragment {
            Some(rest) => format!(
                ", and the URI's fragment continues `{rest}` for it — this ABI states that but \
                 cannot hand it to you yet"
            ),
            None => String::new(),
        }
    )
}

/// [`Events::describe`]'s sentence for an operation a document restricts.
///
/// One function for [`Event::Refused`], [`Event::Asking`] and [`Event::Warned`], because the
/// three differ only in `became`, which says what happened to the operation.
fn restricted(
    operation: pdf_model::restriction::Operation,
    notes: &[String],
    became: &str,
) -> String {
    format!("{operation:?} {became}: {}", notes.join(" "))
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, DocumentId, Viewer};

    use super::Events;
    use crate::kinds::EventKind;
    use crate::status::Status;

    /// A batch out of a real open, so that the accessors are exercised on events a viewer made.
    fn opened() -> Events {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
        )
        .expect("the application note is in the tree");
        let mut viewer = Viewer::new(800, 1000, 1.0);
        Events::new(
            viewer
                .handle(Command::Open {
                    id: DocumentId(7),
                    bytes: bytes.into(),
                    password: None,
                    fragment: None,
                })
                .collect(),
        )
    }

    /// Every event in a real batch describes itself, and the typed accessors agree with the kinds.
    #[test]
    fn a_real_batch_names_and_describes_every_event_it_holds() {
        let events = opened();
        assert!(!events.is_empty(), "opening a document produces events");
        let mut sentences = Vec::new();
        for index in 0..events.len() {
            let kind = events.kind(index).expect("the index is in range");
            let said = events.describe(index).expect("the index is in range");
            assert!(!said.is_empty(), "{kind:?} described itself as nothing");
            sentences.push(format!("{}: {said}", kind.name().trim_end_matches('\0')));
            if kind == EventKind::Opened {
                assert_eq!(events.opened(index), Ok((7, 5)));
            }
        }
        println!("{}", sentences.join("\n"));
    }

    /// An accessor asked about the wrong kind refuses rather than answering zero.
    ///
    /// The property the whole error design rests on: a page count of zero and "this is not an
    /// `Opened`" have to be two answers, because C has no third channel to tell them apart in.
    #[test]
    fn an_accessor_asked_about_the_wrong_kind_says_so() {
        let events = opened();
        let needs_render = (0..events.len())
            .find(|index| events.kind(*index) == Ok(EventKind::NeedsRender))
            .expect("opening a document asks for its first page");
        assert_eq!(events.opened(needs_render), Err(Status::WrongKind));
        assert_eq!(events.page_changed(needs_render), Err(Status::WrongKind));
        assert!(events.render_request(needs_render).is_ok());
        assert_eq!(events.kind(events.len()), Err(Status::OutOfRange));
        assert_eq!(events.describe(events.len()), Err(Status::OutOfRange));
    }

    /// ADR 10158: a save of a document on disk crosses as the bytes to append and how much of the
    /// document's own file they follow, and its bytes are not mistaken for a file's by kind.
    #[test]
    fn an_update_to_append_says_what_it_follows() {
        let update = viewer_core::Appended::of(b"%PDF-1.7 file\nupdate".to_vec(), 13);
        let events = Events::new(vec![
            viewer_core::Event::Appended {
                document: DocumentId(7),
                save: viewer_core::SaveNumber::new(5),
                update,
            },
            viewer_core::Event::Saved {
                document: DocumentId(7),
                save: viewer_core::SaveNumber::new(6),
                bytes: b"%PDF-1.7 file".to_vec(),
            },
        ]);
        assert_eq!(events.kind(0), Ok(EventKind::Appended));
        assert_eq!(events.bytes(0), Ok(&b"\nupdate"[..]));
        assert_eq!(events.appended_after(0), Ok(13));
        assert_eq!(events.appended_after(1), Err(Status::WrongKind));
        assert_eq!((events.save(0), events.save(1)), (Ok(5), Ok(6)));
        assert_eq!(events.appended_after(2), Err(Status::OutOfRange));
    }

    /// A copy a C caller fetched is bound against the digest its signer signed: the signer's own
    /// PDF opens, the same PDF with one byte changed is said and does not, and a policy the event
    /// does not list is out of range (ADR 1753).
    #[test]
    fn a_callers_copy_of_a_policy_is_bound_against_the_signed_digest() {
        use pdf_signature::cms::Digest;
        use pdf_signature::policy::{Commitment, PublishedPolicy};

        let copy = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n%%EOF\n".to_vec();
        let events = Events::new(vec![viewer_core::Event::SignaturePoliciesPublished {
            document: DocumentId(7),
            policies: vec![PublishedPolicy {
                identifier: "2.16.724.1.3.1.1.2.1.9".to_owned(),
                url: "https://example.invalid/policy.pdf".to_owned(),
                commitment: Commitment::Stated {
                    digest: Digest::Sha1,
                    value: Digest::Sha1.compute(&[&copy]),
                },
                specification: None,
            }],
        }]);
        assert_eq!(events.policies(0).map(<[_]>::len), Ok(1));
        let (opens, said) = events.policy_bound(0, 0, copy.clone()).expect("listed");
        assert!(opens, "{said}");
        assert!(
            said.contains("is the document the signer committed to"),
            "{said}"
        );
        let mut altered = copy;
        altered[0] = b' ';
        let (opens, said) = events.policy_bound(0, 0, altered).expect("listed");
        assert!(!opens, "{said}");
        assert!(said.contains("does not hash to the SHA1 digest"), "{said}");
        assert!(
            !said.contains("answered"),
            "no server answered this program: {said}"
        );
        assert_eq!(
            events.policy_bound(0, 1, Vec::new()),
            Err(Status::OutOfRange)
        );
    }

    /// A submission's request crosses whole: its method, its field count, its URL, its media type
    /// and its body (ADR 2060).
    #[test]
    fn a_submission_crosses_with_everything_a_caller_sends() {
        use crate::kinds::MethodKind;
        let events = Events::new(vec![viewer_core::Event::Submit {
            document: DocumentId(3),
            submission: Box::new(pdf_model::submission::Submission {
                url: "https://example.org/form".to_owned(),
                method: pdf_model::submission::Method::Post,
                format: pdf_model::submission::Format::Fdf,
                media_type: "application/vnd.fdf".to_owned(),
                body: b"%FDF-1.2".to_vec(),
                fields: 2,
                owed: vec!["Table 240 bit 11 is owed".to_owned()],
            }),
        }]);
        assert_eq!(
            events.submit(0),
            Ok((
                MethodKind::Post,
                2,
                "https://example.org/form",
                "application/vnd.fdf"
            ))
        );
        assert_eq!(events.bytes(0), Ok(&b"%FDF-1.2"[..]));
        assert_eq!(
            events.submit_owed(0),
            Ok(&["Table 240 bit 11 is owed".to_owned()][..])
        );
        assert_eq!(opened().submit(0).map(|_| ()), Err(Status::WrongKind));
        assert_eq!(opened().submit_owed(0), Err(Status::WrongKind));
    }

    /// A script's question crosses in Adobe's numbers, with the button a closed dialogue answers
    /// and every string it gave — and the strings it did not give are no answer, not "".
    #[test]
    fn a_scripts_question_crosses_in_adobes_numbers() {
        use crate::kinds::{
            AlertButtonKind, AlertButtonsKind, AlertIconKind, ScriptQuestionKind, ScriptTextKind,
        };
        let events = Events::new(vec![
            viewer_core::Event::ScriptAsking {
                document: DocumentId(3),
                number: viewer_core::QuestionNumber::new(1),
                question: viewer_core::ScriptQuestion::Alert {
                    message: "Sure?".to_owned(),
                    icon: viewer_core::AlertIcon::Question,
                    buttons: viewer_core::AlertButtons::YesNo,
                    title: None,
                },
            },
            viewer_core::Event::ScriptAsking {
                document: DocumentId(3),
                number: viewer_core::QuestionNumber::new(1),
                question: viewer_core::ScriptQuestion::Response {
                    question: "Name?".to_owned(),
                    title: Some("Form".to_owned()),
                    default: String::new(),
                    label: None,
                    password: true,
                },
            },
        ]);
        let alert = events.script_question(0).expect("an alert");
        assert_eq!(alert.kind, ScriptQuestionKind::Alert);
        assert_eq!(alert.icon, Some(AlertIconKind::Question));
        assert_eq!(alert.buttons, Some(AlertButtonsKind::YesNo));
        assert_eq!(alert.dismissed, Some(AlertButtonKind::No));
        assert_eq!(events.script_text(0, ScriptTextKind::Message), Ok("Sure?"));
        assert_eq!(
            events.script_text(0, ScriptTextKind::Title),
            Err(Status::NoAnswer)
        );
        let response = events.script_question(1).expect("a response");
        assert_eq!(response.kind, ScriptQuestionKind::Response);
        assert!(response.password);
        assert_eq!(response.dismissed, None);
        assert_eq!(events.script_text(1, ScriptTextKind::Title), Ok("Form"));
        assert_eq!(events.script_text(1, ScriptTextKind::Default), Ok(""));
        assert_eq!(
            events.script_text(1, ScriptTextKind::Label),
            Err(Status::NoAnswer)
        );
        assert_eq!(
            events.script_question(2).map(|_| ()),
            Err(Status::OutOfRange)
        );
    }

    /// A `QUORRA_EVENT_COPIED` hands over what [`viewer_host::copied`] chooses, for every pair of
    /// answers — the one decision ADR 0519 gives every host, called rather than restated.
    ///
    /// The pairs with no page order are the two a restatement got wrong: the decision says a copy
    /// of nothing is no copy, so that a person's clipboard is never emptied, and that holds even
    /// where a structure tree would have answered.
    #[test]
    fn a_copied_event_answers_as_the_hosts_one_decision_does() {
        let pairs = [
            (None, ""),
            (Some("logical"), ""),
            (None, "page"),
            (Some("logical"), "page"),
        ];
        for (logical, page_order) in pairs {
            let events = Events::new(vec![viewer_core::Event::Copied {
                document: DocumentId(7),
                logical: logical.map(str::to_owned),
                page_order: page_order.to_owned(),
            }]);
            let decided = viewer_host::copied(logical.map(str::to_owned), page_order)
                .map(|copied| {
                    (
                        copied.text,
                        copied.order == viewer_host::ContentOrder::Logical,
                    )
                })
                .ok_or(Status::NoAnswer);
            // Compared as borrowed strings, so that the question is the answer and not its type.
            let answered = events.copied(0);
            assert_eq!(
                answered
                    .as_ref()
                    .map(|(text, logical)| (AsRef::<str>::as_ref(text), *logical)),
                decided
                    .as_ref()
                    .map(|(text, logical)| (text.as_str(), *logical)),
                "{logical:?} beside {page_order:?}"
            );
        }
    }
}
