//! The surface-sized buffers one draw holds at once, and the bound on them.
//!
//! # The memory no other bound sees
//!
//! A transparency group is drawn into a buffer the size of the surface before it is composited
//! back (ISO 32000-2 §11.4.1: its elements are "collected together and composited to produce a
//! single colour, shape, and opacity at each point"), and the buffer is held while the elements
//! draw — so every group nested inside it holds one of its own on top. Some constructions hold
//! more than one at a level: §11.4.4's result step under a blend mode of the group's own runs the
//! elements again onto a second buffer, §11.4.6's non-isolated knockout group keeps its initial
//! backdrop, its accumulation and the per-element scratches beside each other, and §11.7.2's
//! four-component blending space draws a second, black half. `pdf_render::MAX_GROUP_DEPTH` bounds
//! how deep the nesting goes and `pdf_render::MAX_GROUP_BLIT_PIXELS` how many pixels are blitted,
//! which is time; neither is the memory alive at the deepest point. A 16-deep chain of
//! non-isolated groups under `/Multiply` on a gibibyte target asks for 32 GiB at once, and an
//! overcommitting kernel grants each reservation (`buffer.rs`) and kills the process when the
//! pages are touched.
//!
//! # What the standard says about a bound like this
//!
//! What it says for `pdf_render::group_cost`'s: ISO 32000-2 §C.3 is informative and declines to
//! characterise memory limits — "\[m]emory limits cannot be characterised as precisely as
//! architectural limits" — and §C.1 makes a computation past a processor's practical limit an
//! error. The number is therefore this project's, argued below and documented as a choice
//! (`CLAUDE.md` principle 5's rule for a place the standard defines nothing); the bound is
//! principle 3's.
//!
//! # Held, counted where the buffers are made
//!
//! [`LiveSurfaces::hold`] is asked before a group's buffers are made, with how many surfaces the
//! group's construction keeps at once, and the [`Held`] it returns gives them back when it is
//! dropped — on every path out, an error included. One ledger is shared by every strip and every
//! nested mask of a draw (`Arc`, as `crate::composited`'s counter is), so the bound is the draw's:
//! a page cut into strips holds its strips' shares of a page-sized surface, which sum to one.
//!
//! Two kinds of buffer are left out, each bounded elsewhere: the group buffers a `MaskCache` keeps
//! between groups (`GROUP_BUFFERS_KEPT`, two a cache), and the clip and soft-mask caches
//! (`MASK_BUDGET`). The target itself is the caller's pixel budget.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::CpuRasterError;
use crate::surface::Surface;

/// Most bytes of surface-sized buffers one draw may hold at once: 4 GiB.
///
/// # Why this number
///
/// It is set so that no page a screen-sized draw can state is refused, whatever it nests. The
/// most any one group level holds while deeper levels draw is seven surfaces — a non-isolated
/// knockout group under a blend mode of its own: its initial backdrop, its accumulation, the
/// transparent backdrop of Table 140's group alpha and that alpha, and the three per-element
/// scratches. Its other moments hold fewer: the finished buffer and the group's soft mask, two
/// halves at most, are three; the buffer and a computed mode's layer are two. And
/// [`pdf_render::MAX_GROUP_DEPTH`] allows sixteen levels, a soft mask's own groups counted among
/// them: 112 surfaces. A
/// 3840 × 2160 surface is 33 177 600 bytes, so the worst nesting the depth bound admits holds
/// 3.72 GB there, under the 4.29 GB of this bound. What it refuses is deep nesting on a target
/// several times a screen — the 32 GiB chain above — and a page that states it is refused by name
/// rather than handed to the kernel. A power of two so that a reader can see no measurement was
/// fitted to.
pub(crate) const LIVE_SURFACE_BYTES: u64 = 1 << 32;

/// The bytes of surface-sized buffers a draw holds at the moment, against its bound.
#[derive(Debug)]
pub(crate) struct LiveSurfaces {
    /// Bytes held now.
    held: AtomicU64,
    /// The most that may be.
    limit: u64,
}

impl LiveSurfaces {
    /// A ledger holding nothing, bounded by `limit` bytes.
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            held: AtomicU64::new(0),
            limit,
        }
    }

    /// Holds `count` buffers the size of `surface` until the returned [`Held`] is dropped.
    ///
    /// # Errors
    ///
    /// [`CpuRasterError::LiveSurfaces`] where they would take what the draw holds past the bound;
    /// nothing is held then.
    pub(crate) fn hold(
        self: &Arc<Self>,
        count: u64,
        surface: Surface,
    ) -> Result<Held, CpuRasterError> {
        let bytes = u64::from(surface.width())
            .saturating_mul(u64::from(surface.rows.height))
            .saturating_mul(4)
            .saturating_mul(count);
        let limit = self.limit;
        self.held
            .try_update(Ordering::AcqRel, Ordering::Acquire, |held| {
                held.checked_add(bytes).filter(|total| *total <= limit)
            })
            .map_err(|held| CpuRasterError::LiveSurfaces {
                demanded: held.saturating_add(bytes),
                limit,
            })?;
        Ok(Held {
            ledger: Arc::clone(self),
            bytes,
        })
    }

    /// The most that may be held.
    pub(crate) fn limit(&self) -> u64 {
        self.limit
    }

    /// Bytes held now.
    #[cfg(test)]
    pub(crate) fn held(&self) -> u64 {
        self.held.load(Ordering::Acquire)
    }
}

/// Buffers held against a [`LiveSurfaces`], given back when this is dropped.
#[derive(Debug)]
pub(crate) struct Held {
    /// The ledger they are held against.
    ledger: Arc<LiveSurfaces>,
    /// How many bytes.
    bytes: u64,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.ledger.held.fetch_sub(self.bytes, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
        Rasterizer, Size, TargetSpec, Transform,
    };

    use super::LIVE_SURFACE_BYTES;
    use crate::{CpuRasterError, CpuRasterizer};

    /// A page-sized fill inside `depth` non-isolated groups, each composited under `/Multiply` and
    /// nested in the last: review 2476 C03's chain, whose every level holds its finished buffer and
    /// the second run §11.4.4's result step draws onto transparency.
    fn chain(depth: usize, side: f32) -> DisplayList {
        let mut list = DisplayList::new(Size::new(side, side));
        let mut square = Path::new();
        square.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        square.push(PathCommand::LineTo(Point::new(side, 0.0)));
        square.push(PathCommand::LineTo(Point::new(side, side)));
        square.push(PathCommand::Close);
        let mut inner = vec![Command::Fill {
            path: Arc::new(square),
            transform: Transform::IDENTITY,
            paint: Paint::Solid(Color::rgb(0.2, 0.5, 0.8)),
            fill_rule: FillRule::NonZero,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        }];
        for _ in 0..depth {
            inner = vec![Command::Group {
                commands: inner,
                alpha: 1.0,
                clip: None,
                mask: None,
                blend: BlendMode::Multiply,
                isolated: false,
                knockout: false,
                alpha_is_shape: false,
                blending: None,
            }];
        }
        for command in inner {
            list.push(command);
        }
        list
    }

    /// Eight levels of two 100 × 100 surfaces each hold 640 000 bytes at the deepest point; under a
    /// bound of 400 000 the draw is refused by name, and the ledger is given back on the way out.
    #[test]
    fn a_chain_past_the_bound_is_refused_by_name() {
        let list = chain(8, 100.0);
        let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("a valid target");
        let mut cpu = CpuRasterizer::new().with_live_surfaces_limit(400_000);
        let refused = cpu.rasterize(&list, target);
        assert!(
            matches!(refused, Err(CpuRasterError::LiveSurfaces { limit: 400_000, demanded }) if demanded > 400_000),
            "{refused:?}"
        );
        assert_eq!(cpu.live_surfaces.held(), 0, "every hold is given back");
        // The same chain under a bound it fits draws, and holds nothing once drawn.
        let mut cpu = CpuRasterizer::new().with_live_surfaces_limit(640_000);
        assert!(cpu.rasterize(&list, target).is_ok());
        assert_eq!(cpu.live_surfaces.held(), 0);
    }

    /// The bound's own argument: the most the depth bound lets a draw nest — sixteen levels of
    /// seven surfaces — fits a 3840 × 2160 surface under it.
    #[test]
    fn the_deepest_nesting_fits_a_screen() {
        let screen = 3840_u64 * 2160 * 4;
        let deepest = u64::try_from(pdf_render::MAX_GROUP_DEPTH).expect("sixteen") * 7 * screen;
        assert!(deepest <= LIVE_SURFACE_BYTES, "{deepest}");
    }
}
