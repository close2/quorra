//! The document in front shown for a moment as one of its signers signed it, in its own place, and then
//! as it is again (ADR 11509).
//!
//! What was signed is an [`Open`](crate::open::Open) of its own, as
//! [`Command::OpenSignedRevision`] opens one, under a name no host learns: a host goes on speaking of the
//! document it opened, and everything it asks about that one by name is answered of the present state.
//! Only what is asked of the *front* is answered of what was signed, because that is what is on the screen.
//!
//! **Nothing can happen to the document meanwhile.** Every command that could do something to it, or move
//! the view, first puts the present state back ([`leaves_it`]) and is then carried out on that one.

use super::{Viewer, damage};
use crate::{Command, DocumentId, Event, InFront};

/// The name of what was signed while it is looked at. A host counts its names from the bottom.
const LOOKED_AT: DocumentId = DocumentId(u64::MAX);

/// What was signed, kept between two looks at it.
#[derive(Debug)]
pub(super) struct Looking {
    /// The document it is an earlier version of, and the file that was open then.
    of: InFront,
    /// Whose version, by [`Command::OpenSignedRevision`]'s count.
    signature: usize,
}

/// Whether `command` leaves what is looked at where it is: it answers what was asked for the picture, or
/// tells something of the window or of the pointer.
fn leaves_it(command: &Command) -> bool {
    matches!(
        command,
        Command::AsSigned(_)
            | Command::RenderReady { .. }
            | Command::Declined { .. }
            | Command::Resize { .. }
            | Command::Tick { .. }
            | Command::Keys(_)
            | Command::Presented
            | Command::Pointer {
                action: crate::PointerAction::Moved,
                ..
            }
    )
}

impl Viewer {
    /// Whether the document in front is shown as somebody signed it, by [`Command::AsSigned`].
    #[must_use]
    pub fn looks_as_signed(&self) -> bool {
        self.looked_at().is_some()
    }

    /// The document whose earlier version is in front.
    fn looked_at(&self) -> Option<DocumentId> {
        (self.focused == Some(LOOKED_AT))
            .then(|| self.looking.as_ref().map(|looking| looking.of.document()))
            .flatten()
    }

    /// The name a host knows the document in front by.
    pub(super) fn front_by_name(&self) -> Option<DocumentId> {
        self.looked_at().or(self.focused)
    }

    /// What `command` is to do, the present state put back first where it is about to do anything.
    pub(super) fn mind_the_look(&mut self, command: Command, events: &mut Vec<Event>) -> Command {
        let Some(of) = self.looked_at() else {
            return command;
        };
        if !leaves_it(&command) {
            self.look_as_it_is(events);
            return command;
        }
        match command {
            // A host names the document it knows; what it could not draw is the page on the screen.
            Command::Declined {
                document,
                page,
                declined,
            } if document == of => Command::Declined {
                document: LOOKED_AT,
                page,
                declined,
            },
            command => command,
        }
    }

    /// [`Command::AsSigned`].
    pub(super) fn look(&mut self, signature: Option<usize>, events: &mut Vec<Event>) {
        match signature {
            Some(signature) if !self.looks_as_signed() => self.look_as_signed(signature, events),
            Some(_) => {}
            None => self.look_as_it_is(events),
        }
    }

    fn look_as_signed(&mut self, signature: usize, events: &mut Vec<Event>) {
        let (Some(id), Some(front)) = (self.focused, self.in_front()) else {
            return;
        };
        let known = self
            .looking
            .as_ref()
            .is_some_and(|looking| looking.signature == signature && looking.of == front)
            && self.documents.contains_key(&LOOKED_AT);
        if !known {
            self.forget_the_look();
            let mut opening = Vec::new();
            self.open_signed_revision(LOOKED_AT, id, signature, &mut opening);
            self.arriving.remove(&LOOKED_AT);
            self.focused = Some(id);
            if !self.documents.contains_key(&LOOKED_AT) {
                let why = opening.into_iter().find_map(|event| match event {
                    Event::OpenFailed { reason, .. } => Some(reason),
                    _ => None,
                });
                let why = why.unwrap_or_else(|| "what was signed cannot be shown".to_owned());
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: vec![why],
                });
                return;
            }
            self.looking = Some(Looking {
                of: front,
                signature,
            });
        }
        let Some(open) = self.documents.get(&id) else {
            return;
        };
        let mut place = open.viewing();
        let newest = open.ink;
        // The page one is at, and not the one of its number: others may have been put in since.
        let page = open
            .on(open.page_index)
            .map(|page| page.object.id)
            .or_else(|| Some(open.page(open.page_index)?.id));
        let there = page
            .flatten()
            .and_then(|page| self.documents.get(&LOOKED_AT)?.page_indices().get(&page));
        let Some(there) = there.copied() else {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec!["This page was not in the document when it was signed.".to_owned()],
            });
            return;
        };
        place.page = there;
        self.focused = Some(LOOKED_AT);
        self.draw_it_anew(newest);
        self.restore(place, &mut Vec::new());
        events.push(damage(self.viewport));
    }

    fn look_as_it_is(&mut self, events: &mut Vec<Event>) {
        let Some(of) = self.looked_at() else {
            return;
        };
        let newest = self.documents.get(&LOOKED_AT).map_or(0, |open| open.ink);
        self.focused = Some(of);
        self.draw_it_anew(newest);
        events.push(damage(self.viewport));
    }

    /// Asks for the pages of the document in front again, as a later state than `newest`: a host keeps
    /// what it drew last of a document by its name, and takes the later state for the one that stands
    /// ([`crate::RenderRequest::ink`]).
    fn draw_it_anew(&mut self, newest: u64) {
        let Some(open) = self.focused_mut() else {
            return;
        };
        open.ink = open.ink.max(newest).saturating_add(1);
        for page in &mut open.on_screen {
            page.shown = None;
            page.pending = None;
        }
    }

    /// The document called `closed` is gone, and what was signed of it with it.
    pub(super) fn mind_what_closed(&mut self, closed: DocumentId) {
        if self
            .looking
            .as_ref()
            .is_some_and(|looking| looking.of.document() == closed)
        {
            self.forget_the_look();
        }
    }

    fn forget_the_look(&mut self) {
        self.looking = None;
        self.documents.remove(&LOOKED_AT);
    }

    /// Of what a command raised, what a host is told while it does not know the name of what is in front.
    pub(super) fn as_the_host_names_it(&self, events: &mut Vec<Event>) {
        let Some(of) = self.looked_at() else {
            return;
        };
        events.retain_mut(|event| match event {
            Event::NeedsRender(request) => {
                if request.document == LOOKED_AT {
                    request.document = of;
                }
                true
            }
            Event::Damage(_) => true,
            Event::Reported { document, .. } | Event::Dirty { document, .. } => {
                *document != LOOKED_AT
            }
            _ => false,
        });
    }
}
