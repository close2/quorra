//! One object's portions, laid on the backdrop once — ISO 32000-2 §11.6.2.
//!
//! > Portions of an object shall not be composited with one another, even if they are described in
//! > a way that would seem to cause overlaps
//!
//! Two of this backend's kernels draw one object in portions, because no one converter states the
//! whole of it: a stroke's rest and its §8.5.3.2 dots (ADR 3006), and a fill's area and the marks
//! §10.7.4 asks for where a subpath of it encloses none (ADR 9686). Where the paint would show that,
//! the portions are united in a buffer of their own and the paint goes through the union once.

use pdf_render::Paint;

use crate::{CpuRasterError, scan};

/// Whether drawing an object's portions one after another through `clip` composites them exactly
/// as drawing their union once would.
///
/// An opaque colour under the normal blend is one case: `(1 − a)(1 − b)` of the backdrop survives
/// either way. `Source` is the other, for any paint: a portion replaces what is under it, and what
/// is under it where two overlap is the same paint. Neither holds through a soft mask, whose value
/// `m` multiplies each portion's shape (§11.3.7.2) and makes the opaque colour a translucent one:
/// `(1 − m)²` of the backdrop would survive a pixel two portions cover (ADR 9879).
pub(crate) fn composites_as_one(
    paint: &Paint,
    blend: tiny_skia::BlendMode,
    clip: scan::Clip<'_>,
) -> bool {
    if clip.carries_a_value() {
        return false;
    }
    match blend {
        tiny_skia::BlendMode::Source => true,
        tiny_skia::BlendMode::SourceOver => {
            matches!(paint, Paint::Solid(colour) if colour.a >= 1.0)
        }
        _ => false,
    }
}

/// The coverage of an object whose portions `draw` lays on an empty surface the size of `pixmap`,
/// met with `clip` as one mark's is, or `None` where the clip is of another size and admits
/// nothing.
///
/// `draw` is handed the surface, opaque white to draw with and no clip. A portion that stands for
/// less area than it covers draws the white at that share of it, so that the union carries every
/// portion's own coverage and the paint is applied to all of them at once.
pub(crate) fn united(
    pixmap: &tiny_skia::PixmapMut<'_>,
    anti_alias: bool,
    clip: scan::Clip<'_>,
    draw: impl FnOnce(
        &mut tiny_skia::PixmapMut<'_>,
        &tiny_skia::Paint<'_>,
        scan::Clip<'_>,
    ) -> Result<(), CpuRasterError>,
) -> Result<Option<tiny_skia::Mask>, CpuRasterError> {
    let mut own = tiny_skia::Pixmap::new(pixmap.width(), pixmap.height())
        .ok_or(CpuRasterError::InvalidPath)?;
    let white = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::WHITE),
        anti_alias,
        ..tiny_skia::Paint::default()
    };
    let unclipped = scan::Clip::Unclipped {
        scratch: clip.scratch(),
    };
    draw(&mut own.as_mut(), &white, unclipped)?;
    Ok(scan::own_coverage(&own, clip))
}

/// Lays `brush`, positioned on the surface already, on `pixmap` once through `shape`.
pub(crate) fn paint_through(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    brush: &tiny_skia::Paint<'_>,
    shape: &tiny_skia::Mask,
) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "`rasterize` refuses a surface beyond MAX_EXTENT = 2^24, which f32 holds exactly"
    )]
    let surface =
        tiny_skia::Rect::from_xywh(0.0, 0.0, pixmap.width() as f32, pixmap.height() as f32);
    if let Some(surface) = surface {
        pixmap.fill_rect(
            surface,
            brush,
            tiny_skia::Transform::identity(),
            Some(shape),
        );
    }
}
