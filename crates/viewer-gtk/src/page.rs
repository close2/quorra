//! Tier 1: the raster the viewer is holding, turned into something GSK can put on the screen.
//!
//! `doc/ui-boundary.md` prices the tier at "one copy per frame", and this module is that copy.
//! [`pdf_render::Raster`] is row-major RGBA with straight alpha and no row padding, which is
//! exactly [`gdk::MemoryFormat::R8g8b8a8`] — so what crosses is a `memcpy` into a
//! [`glib::Bytes`] and no conversion at all. GSK uploads it to the graphics device on its own
//! schedule, which is the part of a native host that is the toolkit's business rather than ours.
//!
//! **One copy per frame, and a frame is not a repaint.** The window places its pictures again after
//! every event, a pointer's move included, and [`Textures`] keeps each page's texture until the
//! page's pixels state another serial, so that an event which changed none of them copies nothing.
//! The same texture object is also what lets GSK keep its upload (ADR 10122).

use gtk4::gdk;
use gtk4::glib;
use pdf_render::{Image, Raster, RasterFormat};
use viewer_core::{PagePixels, PixelSerial};

/// Why a raster could not become a texture.
///
/// Both are conditions GDK's own interface imposes and neither can be reached by any page this
/// program draws today — a raster is bounded by `pdf_render::MAX_EXTENT`, which is 2^24. They are
/// typed and reported rather than asserted away, because the alternative to a report here is a
/// window that shows the previous page and says nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum PixelError {
    /// GDK measures a texture in `i32`, and this raster does not fit.
    #[error("a raster of {width}x{height} exceeds GDK's 32-bit texture dimensions")]
    TooLarge {
        /// The raster's width in pixels.
        width: u32,
        /// Its height.
        height: u32,
    },
    /// The raster holds fewer bytes than its own dimensions call for.
    #[error("a raster of {width}x{height} needs {need} bytes and holds {have}")]
    Short {
        /// The raster's width in pixels.
        width: u32,
        /// Its height.
        height: u32,
        /// How many bytes four channels of those dimensions need.
        need: usize,
        /// How many it holds.
        have: usize,
    },
}

/// The viewer's pixels, as a paintable.
pub(crate) fn texture(raster: &Raster) -> Result<gdk::MemoryTexture, PixelError> {
    // Exhaustive, and that is what ADR 0247 bought: `RasterFormat` is no longer
    // `#[non_exhaustive]`, so a second pixel layout added to `pdf-render` fails to compile *here*
    // — beside the `GDK_MEMORY_R8G8B8A8` this function goes on to name — rather than arriving at
    // runtime as a refusal. This arm is the whole of the check that used to be a catch-all.
    match raster.format {
        RasterFormat::Rgba8 => {}
    }
    samples(raster.width, raster.height, &raster.data)
}

/// The textures a window has on the screen, each kept while the pixels it was made of are shown.
///
/// Counted in `quorra-gtk`, a pointer moved over two still pages at 609 by 862 pixels: 4 199 664
/// bytes copied an event before, none after. What it costs a reader is that a texture has two
/// owners, this and the widget it is set on, and that [`Self::shown`] has to end every placing.
///
/// The key is [`viewer_core::PixelSerial`] alone, which is unique over every page, document and
/// stand-in of the process, so nothing here has to know which page a picture is of.
#[derive(Debug, Default)]
pub(crate) struct Textures {
    /// What the last placing used.
    kept: Vec<(PixelSerial, gdk::MemoryTexture)>,
    /// What this one has used so far.
    used: Vec<(PixelSerial, gdk::MemoryTexture)>,
}

impl Textures {
    /// `pixels` as a texture, and how many bytes were copied to have it: none where the last placing
    /// showed the same pixels.
    pub(crate) fn of(
        &mut self,
        pixels: &PagePixels,
    ) -> Result<(gdk::MemoryTexture, usize), PixelError> {
        let serial = pixels.serial();
        let held = self
            .used
            .iter()
            .chain(&self.kept)
            .find(|(of, _)| *of == serial)
            .map(|(_, texture)| texture.clone());
        let (texture, copied) = match held {
            Some(texture) => (texture, 0),
            None => (texture(pixels)?, pixels.data.len()),
        };
        self.used.push((serial, texture.clone()));
        Ok((texture, copied))
    }

    /// Every picture of this placing has been asked for: a texture none of them used is let go, so
    /// that what is kept is what is on the screen and no more.
    pub(crate) fn shown(&mut self) {
        self.kept = std::mem::take(&mut self.used);
    }
}

/// ISO 32000-2 §12.3.4's miniature, as a paintable.
///
/// The same conversion over a different carrier, which is why it is here rather than in the panel
/// that draws it: [`pdf_render::Image`] states the row-major straight-alpha RGBA8 a [`Raster`]
/// is, and holds it one byte a sample where its layout says so — a grey miniature at a quarter of
/// the bytes. GDK is handed four bytes a sample, so a one-byte miniature is expanded in the copy
/// that crosses anyway, and a four-byte one is borrowed as before (ADR 6453).
pub(crate) fn thumbnail(image: &Image) -> Result<gdk::MemoryTexture, PixelError> {
    samples(image.width, image.height, &image.rgba_samples())
}

/// Row-major RGBA8 with no row padding, as a texture, with GDK's own two limits checked.
fn samples(width: u32, height: u32, data: &[u8]) -> Result<gdk::MemoryTexture, PixelError> {
    let (Ok(wide), Ok(tall)) = (i32::try_from(width), i32::try_from(height)) else {
        return Err(PixelError::TooLarge { width, height });
    };
    let stride = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(4))
        .ok_or(PixelError::TooLarge { width, height })?;
    let need = usize::try_from(height)
        .ok()
        .and_then(|height| height.checked_mul(stride))
        .ok_or(PixelError::TooLarge { width, height })?;
    if data.len() < need {
        return Err(PixelError::Short {
            width,
            height,
            need,
            have: data.len(),
        });
    }
    let bytes = glib::Bytes::from(data);
    Ok(gdk::MemoryTexture::new(
        wide,
        tall,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        stride,
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gtk4::gdk::prelude::TextureExtManual as _;
    use pdf_render::{Image, Raster, RasterFormat, SampleAlpha, SampleLayout};
    use viewer_core::PagePixels;

    /// A texture stands for as long as its pixels do and no longer: placed again it is the same
    /// object and nothing is copied; written in place, or not shown for one placing, it is new.
    #[test]
    fn a_texture_is_kept_until_its_pixels_change() {
        let mut page = PagePixels::new(Raster {
            width: 2,
            height: 1,
            format: RasterFormat::Rgba8,
            data: vec![255; 8],
        });
        let mut textures = super::Textures::default();
        let mut place = |page: Option<&PagePixels>| {
            let placed =
                page.map(|page| textures.of(page).unwrap_or_else(|error| panic!("{error}")));
            textures.shown();
            placed
        };
        let (first, copied) = place(Some(&page)).expect("a page");
        assert_eq!(copied, 8);
        let (again, copied) = place(Some(&page)).expect("a page");
        assert_eq!((copied, &again), (0, &first));
        // The green of the first pixel, which GDK hands back at the byte it was given at.
        page.rows_mut()[1] = 7;
        let (written, copied) = place(Some(&page)).expect("a page");
        assert_eq!(copied, 8);
        assert_ne!(written, first);
        let mut bytes = vec![0; 8];
        written.download(&mut bytes, 8);
        assert_eq!(bytes, page.data);
        assert!(place(None).is_none());
        assert_eq!(
            place(Some(&page)).expect("a page").1,
            8,
            "a texture not shown is let go"
        );
    }

    /// A miniature held one byte a sample is the texture its four-byte twin is (ADR 6453): grey,
    /// and a coverage under a paint whose alpha is partial, with a sample of 0 and one of 255.
    #[test]
    fn a_one_byte_miniature_is_the_texture_of_its_twin() {
        for layout in [
            SampleLayout::Grey,
            SampleLayout::Coverage {
                paint: [200, 30, 90, 180],
            },
        ] {
            let one_byte = Image {
                width: 3,
                height: 2,
                data: Arc::new(vec![0, 255, 7, 90, 128, 33]),
                layout,
                interpolate: false,
                sample_alpha: SampleAlpha::Shape,
            };
            let twin = Image {
                data: Arc::new(one_byte.rgba_samples().into_owned()),
                layout: SampleLayout::Rgba,
                ..one_byte.clone()
            };
            let pixels = |image: &Image| {
                let texture = super::thumbnail(image)
                    .unwrap_or_else(|error| panic!("{layout:?}: no texture: {error}"));
                let mut bytes = vec![0; 3 * 2 * 4];
                texture.download(&mut bytes, 3 * 4);
                bytes
            };
            assert_eq!(pixels(&one_byte), pixels(&twin), "{layout:?}");
        }
    }
}
