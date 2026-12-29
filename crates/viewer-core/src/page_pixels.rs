//! A page's pixels as a window shows them, and the one thing that says they are not the ones shown
//! before (ADR 10122).
//!
//! # Why this exists, with the count
//!
//! A window is painted again after every event, because what it shows is a function of the viewer's
//! state and of nothing else (ADR 0244 finding 5). A native toolkit wants the pixels as an object of
//! its own, a `GdkMemoryTexture` or a `QImage`, so painting again copied every visible page into a
//! new one: 4 199 664 bytes in `quorra-gtk` and 4 297 216 in `quorra-qt` for a pointer moved by a few
//! pixels over two still pages in a 609-pixel column, and ten times that on a large display.
//!
//! # Why a serial, and why it is here
//!
//! What a window needs is one question answered: *are these the pixels I copied?* An event that said
//! "the page changed" would have to be raised by every cause of a change, and the one forgotten is a
//! wrong page on the screen; a comparison of the bytes reads them all to learn that nothing moved;
//! and the address of the bytes is reused by the next frame of the same size (ADR 2168).
//!
//! So the pixels state it themselves. [`PagePixels`] gives no way to write them that leaves its
//! serial standing — it has no `DerefMut`, and [`PagePixels::rows_mut`] takes a new serial before it
//! hands the bytes out — and [`FrameView`](crate::FrameView) carries a [`PagePixels`], so a picture
//! that reaches a window by any route, one added later included, has a serial. The error it can make
//! is one way round: pixels drawn again to the same bytes are a new serial and one copy too many.

use std::ops::Deref;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use pdf_render::Raster;

/// The next serial. One count for the whole process, so that two documents, two pages, or a page
/// and the retained picture that stands in for it can never state the same one.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Which pixels a [`PagePixels`] holds: equal for the same pixels, and never given twice.
///
/// It orders nothing. Which of two pictures is the newer is not a question a window asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelSerial(u64);

impl PixelSerial {
    fn next() -> Self {
        // `Relaxed`: the serial publishes nothing, and all that is asked of it is to be unique.
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// The serial as a number, for a language that has no type for it. Never zero.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A raster a window shows, with the serial of its pixels.
///
/// Read as the [`Raster`] it is. A clone has the same pixels and so the same serial, until one of
/// the two is written. **A clone costs no second raster**: the bytes are shared until one of the two is
/// written, and copied then, so that a confined worker can keep what it sent of a page to compare the
/// next picture with (ADR 11199).
#[derive(Debug, Clone)]
pub struct PagePixels {
    raster: Arc<Raster>,
    serial: PixelSerial,
}

impl PagePixels {
    /// `raster` as pixels no window has been shown.
    #[must_use]
    pub fn new(raster: Raster) -> Self {
        Self {
            raster: Arc::new(raster),
            serial: PixelSerial::next(),
        }
    }

    /// Which pixels these are: a window that copied the pixels of this serial has these.
    #[must_use]
    pub const fn serial(&self) -> PixelSerial {
        self.serial
    }

    /// The bytes, to write in place, under a new serial: a page still being drawn is written row by
    /// row into one raster, and is other pixels each time.
    ///
    /// The serial moves whether or not a byte is written, which is the side to err on.
    pub fn rows_mut(&mut self) -> &mut [u8] {
        self.serial = PixelSerial::next();
        &mut Arc::make_mut(&mut self.raster).data
    }
}

impl From<Raster> for PagePixels {
    fn from(raster: Raster) -> Self {
        Self::new(raster)
    }
}

impl Deref for PagePixels {
    type Target = Raster;

    fn deref(&self) -> &Raster {
        &self.raster
    }
}

#[cfg(test)]
mod tests {
    use super::PagePixels;
    use pdf_render::{Raster, RasterFormat};

    fn grey() -> Raster {
        Raster {
            width: 1,
            height: 1,
            format: RasterFormat::Rgba8,
            data: vec![128, 128, 128, 255],
        }
    }

    /// Two rasters alike to the last byte are two serials, a clone is the same one, and writing
    /// either parts them.
    #[test]
    fn a_serial_is_the_pixels_and_moves_when_they_are_written() {
        let one = PagePixels::new(grey());
        assert_ne!(one.serial(), PagePixels::new(grey()).serial());
        let mut other = one.clone();
        assert_eq!(one.serial(), other.serial());
        other.rows_mut()[0] = 0;
        assert_ne!(one.serial(), other.serial());
        assert_eq!((one.data[0], other.data[0]), (128, 0));
        assert_ne!(one.serial().get(), 0);
    }
}
