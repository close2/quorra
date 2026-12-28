//! A page read for its first look: with a slow JPEG 2000 picture at a coarser level of its own
//! codestream, to stand on the screen while the page is read whole (`doc/questions/A2842`, ADR
//! 10664).
//!
//! ISO 32000-2 §7.4.9 NOTE 3 has the codestream hold every coarser picture inside itself:
//!
//! > If the full-resolution image is densely sampled, an application can select and decode only the
//! > data making up a lower-resolution version, thereby spending less time decoding.
//!
//! # Nobody is given one by mistake
//!
//! [`read`] is the only way to ask, and it answers a [`FirstLook`], whose coarse half is a type of its
//! own that says what it is before the interpretation can be had from it. The request travels inside
//! the view state it reads under, in a field only this module sets, on a copy that does not outlive
//! the call; so [`super::interpret`] and every reading that takes a host's own state — a print's, an
//! export's, a search's, a redaction's, the converter's, the oracle's — decode whole.
//!
//! # Which pictures
//!
//! The ones whose decode is predicted to take longer than a tenth of a second, from the codestream's
//! header and length and no clock (`image::jpx::first_look`), so the answer is a function of the
//! bytes. Never a stencil (§8.9.6.2), a picture with a colour key (§8.9.6.4) or an `Indexed` one
//! (§8.6.6.3): their samples are a shape, a value compared and a place in a table, of which a
//! coarser level holds no mean. A soft mask and an explicit mask are decoded whole. A picture this
//! document has already decoded whole is drawn whole.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pdf_syntax::Document;

use super::{FontCache, Interpretation, Replacement};
use crate::Page;
use crate::image::Detail;
use crate::reference::Supply;
use crate::view::ViewState;

/// What [`read`] read of a page.
#[derive(Debug)]
pub enum FirstLook {
    /// The page itself, as [`super::interpret_replaceable`] reads it: it has no picture that was
    /// worth a first look.
    Whole(Box<(Interpretation, Option<Replacement>)>),
    /// The page with a picture still coarse.
    Coarse(Coarse),
}

/// A page with at least one picture at a coarser level than it is drawn at: what stands on a screen
/// until the page has been read whole.
#[derive(Debug)]
pub struct Coarse(Box<Interpretation>);

impl Coarse {
    /// The page to show meanwhile. A caller owes the page's own reading after it.
    #[must_use]
    pub fn until_the_page_is_read(self) -> Interpretation {
        *self.0
    }
}

/// Reads `page` for its first look, under `state`.
///
/// A page answered [`FirstLook::Whole`] is read once and is done with; one answered
/// [`FirstLook::Coarse`] has to be read again, with [`super::interpret_replaceable`].
#[must_use]
pub fn read(
    document: &Document,
    page: &Page,
    state: &ViewState,
    fonts: &FontCache,
    references: &Supply,
) -> FirstLook {
    let looking = Looking::default();
    let mut state = state.clone();
    state.set_first_look(looking.clone());
    let read = super::interpret_replaceable(document, page, &state, fonts, references);
    if looking.met_a_coarse_picture() {
        FirstLook::Coarse(Coarse(Box::new(read.0)))
    } else {
        FirstLook::Whole(Box::new(read))
    }
}

/// A reading that is a first look, shared by every part of it: whether it drew a coarse picture yet.
#[derive(Debug, Clone, Default)]
pub(crate) struct Looking(Arc<AtomicBool>);

impl Looking {
    /// Whether a picture was drawn coarse.
    fn met_a_coarse_picture(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Two states are one state only where they belong to one reading.
impl PartialEq for Looking {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl ViewState {
    /// Which picture a reading under this state asks an image's decode for.
    pub(crate) fn image_detail(&self) -> Detail {
        match self.first_look() {
            Some(_) => Detail::FirstLook,
            None => Detail::Whole,
        }
    }

    /// Notes that this reading drew a picture coarse.
    pub(crate) fn shows_a_coarse_picture(&self) {
        if let Some(looking) = self.first_look() {
            looking.0.store(true, Ordering::Relaxed);
        }
    }
}
