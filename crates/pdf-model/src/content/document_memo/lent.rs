//! Rasters the memo has no room for, known for as long as a display list holds them.
//!
//! A photograph past the memo's budget was decoded again at every reading of its page, and a page
//! whose photographs together pass it evicted each just before the next reading asked for it —
//! while the list the page is shown from held those very samples (review 3303's P18). So the memo
//! remembers such a raster by a [`Weak`] handle: a reading made while any list still draws it is
//! answered with the same allocation, and the samples go when the last list does.
//!
//! **The budget is unmoved, which is why this needs no word from the owner.** `doc/questions/A1283`
//! bounds what stays alive after the pages that drew it have gone, and nothing here keeps a sample
//! alive. What an entry does hold is its key and the picture's description, and [`Lent::of`] takes
//! none past [`KEY_BYTES`]: [`MOST`] of them are 1 MiB at the worst.
//!
//! **A picture kept as the window of it a page shows (ADR 6941) is known the same way**, under what
//! the page showed as well, and answers a page showing exactly that: the key of a kept entry names
//! the whole image, so this is the only place that can answer one.
//!
//! What it buys, on `issue12841_reduced.pdf`'s 5 280 × 3 792 photograph, shown in part, and on
//! `22060_A1_01_Plans.pdf`'s four of 2 480 × 2 630, is ADR 10294's table. What it costs a reader of
//! the memo is a second place to look, which `Held` alone does.

use std::sync::{Arc, Weak};

use pdf_syntax::{Object, Stream};

use crate::colour::Conversion;
use crate::image::{Parts, Picture, Seen};

/// How many rasters are known at once: more than the photographs one page shows, few enough that a
/// look through them is a handful of address comparisons.
pub(super) const MOST: usize = 32;

/// The smallest raster worth knowing: below it the decode costs less than a place among [`MOST`],
/// which a page of a thousand icons would otherwise take from its photographs. It does not bind a
/// window, whose decode walked the whole image.
const FLOOR: usize = 1 << 20;

/// The most an entry's key may be charged: a `/ColorSpace` entry is the file's to size (ADR 0798).
const KEY_BYTES: usize = 32 << 10;

/// A raster under the memo's own key, its samples held by whoever draws it.
#[derive(Debug)]
pub(super) struct Lent {
    /// The stream whose address is the key. A [`Weak`] keeps the allocation from being handed to
    /// another stream, as the `Arc` of a kept entry does, without keeping the stream's bytes.
    stream: Weak<Stream>,
    colour_spaces: Object,
    fill: [u32; 4],
    into: Conversion,
    /// What the page showed of the image, where `parts` is that window of it; `None` for the whole.
    window: Option<Seen>,
    /// The answer, with an empty buffer where the samples go.
    parts: Parts,
    samples: Weak<Vec<u8>>,
    /// What the memo would charge the raster if it kept it.
    pub(super) bytes: usize,
}

impl Lent {
    /// `parts` as an entry, decoded for a page that shows `seen` of the image, or `None` for one not worth knowing or not knowable: a whole raster under
    /// [`FLOOR`], a key past [`KEY_BYTES`], and a base paired with a mask at device scale, whose
    /// packed bytes lie in the allocation a `Weak` would keep.
    pub(super) fn of(
        stream: &Arc<Stream>,
        (colour_spaces, fill, into): (&Object, [u32; 4], &Conversion),
        (parts, seen): (&Parts, Option<Seen>),
        bytes: usize,
    ) -> Option<Self> {
        // A window of the image nobody can say the extent of answers nothing.
        let window = match parts.within {
            Some(_) => Some(seen?),
            None => None,
        };
        let Picture::Complete(image) = &parts.picture else {
            return None;
        };
        let held = image.data.len();
        if (held < FLOOR && window.is_none()) || bytes.saturating_sub(held) > KEY_BYTES {
            return None;
        }
        let samples = Arc::downgrade(&image.data);
        let mut described = parts.clone();
        if let Picture::Complete(image) = &mut described.picture {
            image.data = Arc::default();
        }
        Some(Self {
            stream: Arc::downgrade(stream),
            colour_spaces: colour_spaces.clone(),
            fill,
            into: into.clone(),
            window,
            parts: described,
            samples,
            bytes,
        })
    }

    /// Whether some list still holds the samples.
    pub(super) fn stands(&self) -> bool {
        self.samples.strong_count() > 0
    }

    /// Whether this is the window of an image, which a kept entry cannot be.
    pub(super) fn is_a_window(&self) -> bool {
        self.window.is_some()
    }

    /// Whether this is `stream`'s whole raster under this `/ColorSpace` entry and conversion, under
    /// whatever fill.
    pub(super) fn is_of(
        &self,
        stream: &Arc<Stream>,
        colour_spaces: &Object,
        into: &Conversion,
    ) -> bool {
        !self.is_a_window() && self.has_key(stream, colour_spaces, into)
    }

    fn has_key(&self, stream: &Arc<Stream>, colour_spaces: &Object, into: &Conversion) -> bool {
        std::ptr::eq(self.stream.as_ptr(), Arc::as_ptr(stream))
            && self.into == *into
            && self.colour_spaces == *colour_spaces
    }

    /// Whether this answers a `Do` whose whole key this is, on a page that shows `seen` of it.
    pub(super) fn answers(
        &self,
        stream: &Arc<Stream>,
        (colour_spaces, fill, into): (&Object, [u32; 4], &Conversion),
        seen: Option<Seen>,
    ) -> bool {
        self.fill == fill
            && (self.window.is_none() || self.window == seen)
            && self.has_key(stream, colour_spaces, into)
    }

    /// The raster, with the samples the list that draws it holds; `None` once none does.
    pub(super) fn parts(&self) -> Option<Parts> {
        let samples = self.samples.upgrade()?;
        let mut parts = self.parts.clone();
        if let Picture::Complete(image) = &mut parts.picture {
            image.data = samples;
        }
        Some(parts)
    }
}
