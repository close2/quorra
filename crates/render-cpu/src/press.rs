//! A page composited in a four-component press, ended as that press's ink rather than as the
//! screen's colour (ISO 32000-2 §11.4.7, §8.6.5.7; ADR 9142).
//!
//! §11.4.7 composites a page in its blending colour space and then converts the result "if the
//! colour spaces are not equivalent" to the native colour space of the output device. Where the
//! page composites in a press and the output device *is* that press — a print whose spool states
//! its colourants in the press's profile — the two are equivalent, and §8.6.5.7 says what that
//! buys:
//!
//! > In cases where a source colour space accurately represents the particular output device being
//! > used, a PDF processor should avoid converting the component colour values but use the source
//! > values directly as output values.
//!
//! So the pair a four-component page is drawn as (`pdf_render::blending`) is not resolved here: it
//! is laid on paper and read as ink. Which press the list composites in is the interpreter's to
//! say, and whether it is the print's is the caller's (`pdf_model::output_intent::PrintPress`).

use pdf_render::{DisplayList, TargetSpec};

use crate::surface::Surface;
use crate::{CpuRasterError, CpuRasterizer};

/// A page drawn in a press's own four components and laid on paper: four bytes a pixel, row-major
/// with no padding, each a colourant's ink from 0 (none) to 255 (solid), in the order cyan,
/// magenta, yellow, black.
///
/// Opaque by construction: paper is under every pixel, and a pixel nothing painted is paper, all
/// four colourants at zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressRaster {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The ink, `width × height × 4` bytes.
    pub cmyk: Vec<u8>,
}

impl CpuRasterizer {
    /// Draws `list` onto `target` and hands back the press's components it composited in, laid on
    /// paper, rather than the screen's colour (ADR 9142).
    ///
    /// The compositing is [`pdf_render::Rasterizer::rasterize`]'s, call for call; only the ending
    /// differs. Each raster of the pair holds §11.3.4's additive complement `v`, premultiplied by
    /// the page's one alpha `α`, so a pixel over paper — additive 1.0, no ink — holds
    /// `v + (1 − α)`, and the colourant's ink is the complement of that, `α − v`. In eight bits
    /// that is a subtraction, exact. The medium's colour does not enter: on a press the medium is
    /// the paper, and paper is no ink. §10.5's transfer functions go on the planes first, each
    /// colourant through its own.
    ///
    /// # Errors
    ///
    /// [`CpuRasterError::NotInPress`], before anything is drawn, for a list that does not
    /// composite in four components, and one carrying §10.8.3's spot planes; otherwise as
    /// [`pdf_render::Rasterizer::rasterize`].
    pub fn rasterize_press(
        &mut self,
        list: &DisplayList,
        target: TargetSpec,
    ) -> Result<PressRaster, CpuRasterError> {
        if list.blending().is_none() || list.black().is_none() {
            return Err(CpuRasterError::NotInPress(
                "the page does not composite in four components",
            ));
        }
        if list.separation().is_some() {
            return Err(CpuRasterError::NotInPress(
                "the page carries spot planes for a simulated press (§10.8.3)",
            ));
        }
        let whole = Surface::whole(target);
        let (mut chromatic, pair) = self.composite_page(list, whole)?;
        let Some((_, mut black)) = pair else {
            return Err(CpuRasterError::NotInPress(
                "the page does not composite in four components",
            ));
        };
        // ISO 32000-2 §10.5 on the press the page prints on, a CMYK device:
        //
        // > Transfer functions shall always operate in the native colour space of the output
        // > device, regardless of the colour space in which colours were originally specified.
        //
        // so each plane takes its colourant's function before the ink is read, "a CMYK device
        // shall use all four". `resolve_press_transfers` is the clause's one statement for a
        // press's planes (ADR 3769), with no spot planes here; the device the channel was built
        // for does not enter, because this ending is the press whatever the screen would be.
        // ADR 9174.
        if let Some(channel) = list.transfers() {
            pdf_render::resolve_press_transfers(
                channel,
                list,
                target,
                chromatic.data_mut(),
                black.data_mut(),
                &mut [],
                |shapes| self.coverage(shapes, target, whole),
            )?;
        }
        // §14.11.2.1's crop, as `strips::finish_rows` applies it to the screen's page: nothing of
        // the page shows outside it, so neither plane holds ink there.
        if let Some(crop) = pdf_render::crop_area(list, target) {
            pdf_render::crop_to_page(chromatic.data_mut(), target.width, 0, crop);
            pdf_render::crop_to_page(black.data_mut(), target.width, 0, crop);
        }
        let mut cmyk = Vec::new();
        cmyk.try_reserve_exact(chromatic.data().len())
            .map_err(|_| CpuRasterError::Allocation {
                width: target.width,
                height: target.height,
            })?;
        for (process, ink) in chromatic
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(black.data().as_chunks::<4>().0)
        {
            let [red, green, blue, alpha] = *process;
            // The black raster carries black's complement in each of its three channels.
            cmyk.extend_from_slice(&[
                alpha.saturating_sub(red),
                alpha.saturating_sub(green),
                alpha.saturating_sub(blue),
                alpha.saturating_sub(ink[0]),
            ]);
        }
        Ok(PressRaster {
            width: target.width,
            height: target.height,
            cmyk,
        })
    }
}

#[cfg(test)]
mod tests;
