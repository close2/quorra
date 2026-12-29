//! What the last frame answer carried of each page, so that a page that is still what it was is named
//! and not sent again (ADR 10210).
//!
//! # Why this exists, with the count
//!
//! A window asks [`Query::Frame`](viewer_core::Query::Frame) after every command, because what it
//! shows is a function of the worker's state and of nothing else, and most commands leave every page
//! as it was: a scroll moves two still pages, a pointer moves none. The answer carried each page
//! whole all the same. A page of 800 by 1000 pixels is 3 200 000 bytes at every notch of a wheel,
//! written, read and copied into a new texture, to arrive at the picture already on the screen.
//!
//! # Who decides that a page is unchanged, and who checks it
//!
//! **The worker decides**, because it alone knows, and it decides by identity: the serial of the
//! pixels ([`PixelSerial`], given once in a process and moved by every write) or the allocation of the
//! display list, which nothing writes once it is shared. An edit, a layer switched off, a redaction
//! or a new magnification makes other pixels or another list, so no change can leave the identity
//! standing, and none has to remember to say it happened.
//!
//! **The host checks**, because the worker is the untrusted side. The query names the last frame
//! answer the host took whole, so a worker names a page only against an answer the host has; and a
//! page named that the host does not hold in that form is a
//! [`ProtocolError`](super::error::ProtocolError), never a picture ([`HeldLists`](super::HeldLists)).
//! What a lying worker gains is the page it last sent, which it could have sent again.
//!
//! **The pages the view turned away from last are named too** (ADR 11198). The worker reads none of
//! them again on a turn back and the host holds their marks still, so what crossed was the encoding
//! of a page both had: 988 KiB for one of `doc/checks/confined-path.toml`'s, 0.35 KiB now. The question
//! says whether the host holds them still, and nothing else may be named from before the last answer. What the store costs the worker is a weak reference a page.
//!
//! **Pixels that are others are compared with those sent** ([`super::changes`], ADR 11199).
//!
//! **Nothing here outlives the worker**: both sides start at no answer, and a worker started again is
//! asked by a host that starts again with it.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use pdf_render::{DisplayList, TargetSpec};
use viewer_core::{PagePixels, PixelSerial};

use super::changes::{self, Patch};
use super::query::FrameHeld;
use super::windowed::Window;

/// One page as an answer carried it, by the identity of what was carried.
#[derive(Debug)]
pub(super) enum SentPage {
    /// Its whole raster.
    Pixels(PixelSerial),
    /// A window of it, drawn for this target.
    Window(PixelSerial, TargetSpec),
    /// Its marks, at whatever target: the target is sent each time.
    ///
    /// Weak, so that this holds no page's marks alive; and a weak reference keeps the allocation's
    /// address from being given to another list, so equal addresses are one list.
    Marks(Weak<DisplayList>),
}

impl SentPage {
    /// The marks `list`, as an answer carries them.
    pub(super) fn marks(list: &Arc<DisplayList>) -> Self {
        Self::Marks(Arc::downgrade(list))
    }

    /// Whether the two are the same pixels, or the same marks.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Pixels(one), Self::Pixels(two)) => one == two,
            (Self::Window(one, at), Self::Window(two, there)) => one == two && at == there,
            (Self::Marks(one), Self::Marks(two)) => Weak::ptr_eq(one, two),
            _ => false,
        }
    }
}

/// The last frame answer this worker gave: its number, and what it carried.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    /// Which answer it was, counted from one; zero before the first.
    answer: u64,
    pages: BTreeMap<usize, SentPage>,
    /// The pages an answer carried as marks that the next did not: the last ones to go, less those that
    /// came back. A host keeps the same ones, by the same rule ([`super::HeldLists`]), and says whether
    /// it still does.
    left: BTreeMap<usize, SentPage>,
    /// The pixels the last answer carried, whole or a window, where there was room to keep them
    /// ([`changes::MOST_KEPT`]).
    pixels: BTreeMap<usize, Pixels>,
}

/// Pixels sent, shared with the viewer that drew them while it shows them still.
#[derive(Debug)]
struct Pixels {
    /// Which window of the page they are, or none for the whole of it.
    of: Option<(TargetSpec, Window)>,
    raster: PagePixels,
}

impl Sent {
    /// Starts the next answer, to a host that holds `held`, and gives its number.
    ///
    /// A host that did not take the last answer, one it had no room for or could not read, holds
    /// none of its pages, so nothing is named against it and every page crosses whole.
    pub(super) fn next(&mut self, held: FrameHeld) -> u64 {
        if held.answer != self.answer {
            self.pages.clear();
            self.left.clear();
            self.pixels.clear();
        }
        self.answer = self.answer.saturating_add(1);
        self.answer
    }

    /// Whether the host that holds `held` has `page` as exactly `now`: from the last answer, or as
    /// one of the pages the view turned away from.
    pub(super) fn carried(&self, page: usize, now: &SentPage, held: FrameHeld) -> bool {
        let is_now = |pages: &BTreeMap<usize, SentPage>| {
            pages.get(&page).is_some_and(|before| before.is(now))
        };
        is_now(&self.pages) || (held.left && is_now(&self.left))
    }

    /// The boxes in which `raster`, the window `of` the page where it is one, is not what the last
    /// answer carried of `page`; `None` where it crosses whole.
    pub(super) fn changed(
        &self,
        page: usize,
        of: Option<(TargetSpec, Window)>,
        raster: &PagePixels,
    ) -> Option<Vec<Patch>> {
        let kept = self.pixels.get(&page).filter(|kept| kept.of == of)?;
        changes::changed(&kept.raster, raster)
    }

    /// `raster` crosses, and is kept for the next answer where all that is kept has room.
    pub(super) fn keep(
        &mut self,
        page: usize,
        of: Option<(TargetSpec, Window)>,
        raster: &PagePixels,
    ) {
        self.pixels.remove(&page);
        let kept = self.pixels.values().fold(raster.data.len(), |sum, kept| {
            sum.saturating_add(kept.raster.data.len())
        });
        if kept <= changes::MOST_KEPT {
            let raster = raster.clone();
            self.pixels.insert(page, Pixels { of, raster });
        }
    }

    /// The answer carries `pages`. Of what it does not carry, only the pages that were in the answer
    /// before it are remembered, as the ones left.
    pub(super) fn is(&mut self, pages: BTreeMap<usize, SentPage>) {
        self.pixels.retain(|page, _| {
            pages
                .get(page)
                .is_some_and(|sent| !matches!(sent, SentPage::Marks(_)))
        });
        self.left.retain(|page, _| !pages.contains_key(page));
        let gone: BTreeMap<_, _> = std::mem::replace(&mut self.pages, pages)
            .into_iter()
            .filter(|(page, sent)| {
                matches!(sent, SentPage::Marks(_)) && !self.pages.contains_key(page)
            })
            .collect();
        if !gone.is_empty() {
            self.left = gone;
        }
    }
}
