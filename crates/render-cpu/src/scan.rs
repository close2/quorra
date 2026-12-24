//! The one place a path reaches `tiny-skia`'s scan converter, and the range that bounds it.
//!
//! # Why this module exists
//!
//! ISO 32000-2 §10.7 leaves scan conversion to the device and states no bound on a
//! coordinate, and §7.3.3 hands the range of a number to the implementation outright:
//!
//! > The range and precision of numbers may be limited by the internal representations used in
//! > the computer on which the PDF processor is running; Annex C, "Advice on maximising
//! > portability", gives these limits for typical implementations.
//!
//! That annex is informative and gives no figure for a coordinate — its entry for real numbers
//! says only that computers "often" use IEEE 754. So the magnitude a page may state is this
//! processor's to decide, and a page whose content stream was damaged in transit states one
//! nobody decided.
//!
//! `tiny-skia`'s scan converter does its arithmetic in 16.16 fixed point, and its
//! anti-aliased path supersamples by four before it gets there. The library says the
//! consequence itself, in the comment above `DrawTiler`: its fixed-point types are limited by
//! 8192 and 32768, which means that it cannot render a path larger than 8192 onto a pixmap —
//! and again beside the constant that enforces it, 8K being one too big because `8K << 2` is
//! 32768 and too big for `Fixed`. What it bounds by that number is the **pixmap**, which it
//! tiles; what it does not bound is the **path**, whose coordinates run through the same
//! arithmetic. `SuperBlitter::blit_h` carries a comment admitting as much — a hack, it says,
//! until somebody works out why the cubics go beyond the bounds — and handles only the left
//! side of the overrun.
//!
//! A path that leaves the range therefore produces coverage the arithmetic does not define,
//! and on the right geometry it walks `AlphaRuns`' run buffer past its end and unwraps a
//! `None`. That is a **panic in a dependency reachable from a document**, and under
//! `[profile.release]`'s `panic = "abort"` it is the whole process: two of 65 944 crawled
//! documents reach it (ADR 0269).
//!
//! # What is done about it, and why it is not a refusal
//!
//! The **non**-anti-aliased scan converter takes the same geometry without complaint, which
//! is checkable and was checked: over the reduction in ADR 0269, magnitudes from 10³ to 10³⁰
//! all return, and where the anti-aliased converter also returns the two agree to within the
//! anti-aliasing of the edges (13 250 820 against 13 252 311 of ink, 0.011%). `tiny-skia`
//! makes the same substitution one branch over for its own overflow test — `path_aa::fill_path`
//! calls `path::fill_path` when the clipped bounds would overflow the shift — so this is the
//! library's own remedy applied where its test does not reach.
//!
//! So a path outside the range is **not given to the library's anti-aliased converter** rather
//! than refused. A refusal would cost the page: `CpuRasterError` stops the whole raster, so one
//! damaged path would take every mark after it, and this backend is the correctness oracle. The
//! aliased converter refuses one path only, one whose edges on the page's grid pass
//! `aliased::MOST_EDGES`: nothing here draws that mark within the memory the bound allows, and a
//! page drawn without it would be a plausible wrong image, which is `crate::composited`'s argument
//! for its own bound (ADR 6285).
//!
//! **The range is the library's, and it withdraws the library's anti-aliasing only.** The
//! closed form of a rectangle and [`crate::area`]'s integral state every coordinate against the
//! mark's own region in this crate's own floating point, so a mark past the range is still
//! measured where it lies, and only a mark both of them decline is drawn by the aliased converter,
//! at a cost of at most half a pixel of edge quality on a shape whose extent is past 8191 device
//! pixels. That matters on any page drawn wider or taller than that, where every mark on its far
//! side is past the range however small it is, and the page drawn whole would otherwise lose its
//! anti-aliasing there while a window of the same page, its corner moved to the origin, kept it
//! (ADR 2058).
//!
//! **And the range is asked of the page, not of the surface** — [`library_reaches`]. A mark the
//! library draws itself, a §11.4.6 knockout element above all, past the range on the page is past
//! it in every strip, band and window of that page, so each of them draws it as the page drawn
//! whole does; the surface is asked as well, because it is the surface's coordinates the library
//! is handed (ADR 2166).

use crate::CpuRasterError;

mod aliased;
mod hairline_edge;
mod surface_edge;

/// The largest device coordinate the anti-aliased scan converter's arithmetic can express.
///
/// `tiny-skia`'s own number, for its own stated reason: supersampling shifts a coordinate left
/// by two before it becomes 16.16 fixed point, and `8192 << 2` is 32768, which its `Fixed` type
/// cannot hold. The library applies it to the pixmap it draws into; this module applies it to
/// the geometry, which is the half it leaves open.
pub(crate) const SUPERSAMPLED_LIMIT: f32 = 8191.0;

/// The largest device coordinate [`crate::area`] measures a mark at.
///
/// Below 2^15 an `f32` states a coordinate to 2^-9 of a pixel or finer, under half the
/// integral's own flattening tolerance of 1/256; past it the edges' crossings carry less precision
/// than the measurement is built on, and a damaged stream's spike to 10^25 carries none at all —
/// measured, `4605705.pdf`'s page lost a third of its ink to it. So past this the mark goes to
/// the library's converter, drawn aliased by the range above, as it was before ADR 2058.
pub(crate) const MEASURED_LIMIT: f32 = 32_767.0;

/// Whether `bounds` lies inside [`SUPERSAMPLED_LIMIT`] on both axes.
fn within(bounds: Option<tiny_skia::Rect>) -> bool {
    within_limit(bounds, SUPERSAMPLED_LIMIT)
}

/// Whether `bounds` lies inside `limit` on both axes.
fn within_limit(bounds: Option<tiny_skia::Rect>, limit: f32) -> bool {
    // `None` is a rectangle the transform could not produce — a coordinate that overflowed or
    // is not finite, or a transform that collapses the mark — which is exactly the case this is
    // here to keep out.
    bounds.is_some_and(|bounds| {
        bounds.left() >= -limit
            && bounds.top() >= -limit
            && bounds.right() <= limit
            && bounds.bottom() <= limit
    })
}

/// Whether [`crate::area`] measures `path` drawn under `at`: its device extent inside
/// [`MEASURED_LIMIT`] (ADR 2058).
fn measurable(path: &tiny_skia::Path, at: tiny_skia::Transform) -> bool {
    within_limit(path.bounds().transform(at), MEASURED_LIMIT)
}

/// Whether `path` drawn under `at` stays inside the range, grown by `outset` first.
///
/// The outset is in the **path's** own space, which is where a stroke's width is stated, so it
/// is applied before `at` rather than after: a caller with a transform does not have to take a
/// singular value of it to say how far a stroke reaches. A fill passes zero.
fn expressible(path: &tiny_skia::Path, at: tiny_skia::Transform, outset: f32) -> bool {
    let reach = if outset.is_finite() {
        outset.max(0.0)
    } else {
        f32::MAX
    };
    within(
        path.bounds()
            .outset(reach, reach)
            .and_then(|bounds| bounds.transform(at)),
    )
}

/// Whether the library's converter, handed `path` where `place` says, anti-aliases it: `path`
/// grown by `outset` inside the range on the page's grid **and** on the surface.
///
/// The page's grid decides, because §10.7.4 identifies a pixel by its device coordinates alone and
/// a strip, a band or a window of a page past the range would otherwise anti-alias a mark the page
/// drawn whole draws aliased — 620 pixels of a knockout group's stroke on a page 9 000 pixels
/// across (ADRs 2149, 2166). The surface is asked as well because its coordinates are what the
/// library is handed, and outside the range they are what its arithmetic cannot hold: a window
/// whose corner lies more than the range beyond a mark's near side is the one place the two
/// answers part, and there the library is kept inside its range rather than the window inside
/// the page's answer.
fn library_reaches(path: &tiny_skia::Path, place: Place, outset: f32) -> bool {
    expressible(path, place.grid, outset) && expressible(path, place.at, outset)
}

/// Anti-aliasing, kept only where the scan converter's arithmetic reaches the geometry.
fn keep_anti_alias(anti_alias: bool, expressible: bool) -> bool {
    anti_alias && expressible
}

/// The widest and tallest surface `tiny-skia`'s rectangle scan converter draws on.
///
/// `tiny_skia::PixmapMut::fill_rect` takes that converter only where its `DrawTiler` is not
/// required — both sides at most `DrawTiler::MAX_DIMENSIONS`, the library's own `8192 - 1` — and
/// on a larger surface builds a path from the rectangle and hands it to the supersampled converter
/// one tile at a time. So the closed form [`fill_rectangles`] is for is lost to a quarter of a
/// pixel on every rectangle of a page drawn past it, and a window of that page drawn on a surface
/// of its own keeps it: on the owner's witness at 9.3 times the fit, 11 176 pixels wide, the same
/// edge of one glyph's bar came out 0 on the page and 58 in its window (ADR 2058).
const RECTANGLE_SURFACE_LIMIT: u32 = 8191;

/// Whether `tiny-skia`'s rectangle scan converter reaches every surface of the page `scratch` was
/// made for — the page's own extent, and that of `pixmap`, the surface drawn on now.
///
/// **Asked of the page and not of the surface alone**, because a strip of a page past the limit is
/// a surface under it. The first strip, whose origin is the page's, then handed a rectangle to the
/// library's 8.8 converter where the page drawn whole wrote the closed form, and the two state a
/// fractional edge a level apart — 183 and 184 on a bar of `issue12810.pdf` at 4×, a page 10 368
/// rows tall — so the same pixel depended on how the page was divided (trap 146, ADR 2116). Asked
/// of the page, every strip of it takes the converter the page drawn whole takes. The surface is
/// asked as well so that no surface past the limit is ever handed to the library's tiler, whatever
/// page it belongs to.
fn rectangle_converter_reaches(pixmap: &tiny_skia::PixmapMut<'_>, scratch: &Scratch) -> bool {
    let reaches = |(width, height): (u32, u32)| {
        width <= RECTANGLE_SURFACE_LIMIT && height <= RECTANGLE_SURFACE_LIMIT
    };
    reaches((pixmap.width(), pixmap.height())) && scratch.page.is_none_or(reaches)
}

/// The device rectangles a mark **is**, where `pdf_render::edge` says it is rectangles at all —
/// ISO 32000-2 §10.7.4 and §11.6.2.
///
/// A rectangle's coverage of a pixel is the product of two one-dimensional overlaps, exactly, at
/// every placement (`pdf_render::rectangle_coverage`), where the supersampled path converter
/// rounds an axis-aligned edge to a quarter. This is what says whether that closed form applies
/// and to which rectangles, and it is the shared crate's answer rather than this backend's: trap
/// 2's rule is that a decision either backend can make alone is a decision neither has made.
///
/// # Why the two multi-rectangle variants are different types rather than one list
///
/// §11.6.2 makes a path's subpaths portions of **one object** and forbids compositing portions
/// with one another. Drawing them one at a time composites nothing only while no device pixel
/// receives two of them, which is `pdf_render::share_a_device_pixel`'s question — so
/// [`Exact::Several`] may be built only from rectangles that answer it `false`, and every consumer
/// here is written on that basis: [`mask_rectangle`] takes the larger of what it writes and what is
/// there, which is the covered area only where no pixel is written twice. ADR 0583.
///
/// [`Exact::Shared`] is the other half, and it is a variant rather than a flag because the two
/// admit *different constructions* rather than the same one under a condition. Its portions may not
/// be composited with the backdrop separately at all, so it is drawn by summing their areas into
/// one coverage buffer and blitting the paint through it once — [`intersected`], which every
/// consumer reaches through, and never [`tiny_skia::PixmapMut::fill_rect`] per rectangle. Where
/// that construction declines the mark falls back to the single supersampled conversion, which
/// honours the clause already and only measures it to a quarter. ADR 0590.
#[derive(Debug, Default, Clone)]
pub(crate) enum Exact {
    /// The mark is not a rectangle, or nobody asked.
    #[default]
    Unknown,
    /// Not rectangles either, and known to overlap itself: the outline a stroker returns, whose
    /// offset contours cross one another at the joins. `crate::area` measures every row of such a
    /// mark as the filled set rather than waiting for a row to show an overlap, because a stroke
    /// thinner than a few pixels shows none — ISO 32000-2 §11.6.2, ADR 1341.
    Outline,
    /// Not rectangles, and a union of convex pieces that overlap one another almost everywhere:
    /// the stroke of a curve bending more tightly than its half-width, stated as its chords' bands
    /// and joins (ADR 1348). `crate::area`'s second measurement would settle nearly every row of
    /// it pair by pair, which is quadratic in pieces that all overlap, so `crate::area::fill_union`
    /// finds the union's boundary once for the whole mark and measures that (ADR 2122).
    Pieces,
    /// One rectangle, which is the common case and allocates nothing.
    One(tiny_skia::Rect),
    /// Several, whose device pixel footprints are pairwise disjoint — see the type's comment.
    Several(Vec<tiny_skia::Rect>),
    /// Several with disjoint interiors, two of which fall in one device pixel — see the type's
    /// comment.
    Shared(Vec<tiny_skia::Rect>),
}

impl Exact {
    /// These rectangles stated on a grid on which the surface begins at `corner`, moved onto the
    /// surface: each edge less a whole number of pixels, which is exact for every edge on or near
    /// the surface (ADR 2133). [`Exact::Unknown`] where a moved rectangle is not one.
    pub(crate) fn moved(self, corner: (u32, u32)) -> Self {
        if corner == (0, 0) {
            return self;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "`rasterize` refuses a corner beyond MAX_EXTENT = 2^24, which f32 holds exactly"
        )]
        let (x, y) = (corner.0 as f32, corner.1 as f32);
        let moved = |rect: tiny_skia::Rect| {
            tiny_skia::Rect::from_ltrb(
                rect.left() - x,
                rect.top() - y,
                rect.right() - x,
                rect.bottom() - y,
            )
        };
        let all = |rects: Vec<tiny_skia::Rect>| -> Option<Vec<tiny_skia::Rect>> {
            rects.into_iter().map(moved).collect()
        };
        match self {
            Self::One(rect) => moved(rect).map_or(Self::Unknown, Self::One),
            Self::Several(rects) => all(rects).map_or(Self::Unknown, Self::Several),
            Self::Shared(rects) => all(rects).map_or(Self::Unknown, Self::Shared),
            other @ (Self::Unknown | Self::Outline | Self::Pieces) => other,
        }
    }

    /// The rectangles, in the path's own order. Empty for [`Exact::Unknown`].
    fn iter(&self) -> impl Iterator<Item = tiny_skia::Rect> + '_ {
        let (one, several) = match self {
            Self::Unknown | Self::Outline | Self::Pieces => (None, [].as_slice()),
            Self::One(rect) => (Some(*rect), [].as_slice()),
            Self::Several(rects) | Self::Shared(rects) => (None, rects.as_slice()),
        };
        one.into_iter().chain(several.iter().copied())
    }

    /// Whether `pdf_render::edge` answered at all for this mark.
    pub(crate) fn is_some(&self) -> bool {
        !matches!(self, Self::Unknown | Self::Outline | Self::Pieces)
    }

    /// Whether two portions of this mark fall in one device pixel — ISO 32000-2 §11.6.2.
    ///
    /// The condition under which the portions may not be composited with the backdrop one at a
    /// time, so that the whole mark is one composition however it is clipped.
    fn portions_share_a_pixel(&self) -> bool {
        matches!(self, Self::Shared(_))
    }

    /// Whether the closed form applies here at all: rectangles were found and every one of them
    /// lies inside the range this converter's arithmetic reaches.
    fn usable(&self) -> bool {
        self.is_some() && self.iter().all(|rect| within(Some(rect)))
    }

    /// [`Self::usable`] on a surface whose corner on the page's grid is `corner`, its rectangles
    /// stated on that surface: inside the range there and on the page's grid, so that every
    /// surface of a page takes for a rectangle the converter the page drawn whole takes (ADR 2166).
    fn usable_on(&self, corner: (u32, u32)) -> bool {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a corner on a target `rasterize` bounds by MAX_EXTENT = 2^24, every integer \
                      below which is exact in f32"
        )]
        let (columns, rows) = (corner.0 as f32, corner.1 as f32);
        self.usable()
            && self.iter().all(|rect| {
                within(tiny_skia::Rect::from_ltrb(
                    rect.left() + columns,
                    rect.top() + rows,
                    rect.right() + columns,
                    rect.bottom() + rows,
                ))
            })
    }

    /// Whether a rectangle of this mark lies inside one device row and short of filling it.
    ///
    /// `tiny-skia`'s rectangle converter states such a rectangle by a branch of its own, the row's
    /// coverage `bottom − top − 1` in 8.8 fixed point, and that is under the area at every
    /// placement — on 2 079 dyadic rectangles of one row, every one, 1 519 of them by more than
    /// half a level, and 1.5 levels at `19.6–19.9` — which is the side §10.7.4's third sentence
    /// forbids: "\[t]he area covered by painted pixels shall always be at least as large as the
    /// area of the original shape." [`mask_rectangle`]'s closed form is within half a level of
    /// every one of them, so a mark holding such a rectangle is written by it (ADR 2117). Asked of
    /// the rectangle's own extent, which a strip's whole-row origin does not change, so every
    /// division of a page takes the same converter for it.
    fn holds_a_rectangle_inside_one_row(&self) -> bool {
        self.iter().any(|rect| {
            rect.bottom() - rect.top() < 1.0 && rect.bottom() <= rect.top().floor() + 1.0
        })
    }
}

/// What the mask a mark is drawn through **is**, which is what decides how the two compose.
///
/// The two are different mechanisms in ISO 32000-2 and the standard states them with different
/// words. §10.7.4's clipping paragraph states a region as a *set of pixels*:
///
/// > For clipping, the clipping region consists of the set of pixels that would be included by
/// > a fill operation. Subsequent painting operations shall affect a region that is the
/// > intersection of the set of pixels defined by the clipping region with the set of pixels
/// > for the region to be painted.
///
/// §11.6.5 defines a soft mask's *values*, and §11.3.7.2 states what is done with them: the
/// mask shape `fₘ` is one of three inputs of which "\[t]he three shape inputs shall be
/// multiplied together, producing an intermediate value called the source shape". A product
/// the standard asks for, in other words, where the clip is a set the standard intersects.
///
/// **§8.5.4 also states the order the two go in**, which is what lets a mask carrying both stay
/// apart rather than collapsing into a `Value`: the clipping path constrains the *object's* own
/// shape — "\[t]he effective shape is the intersection of the object's intrinsic shape with the
/// clipping path" — and it is that effective shape which then enters §11.3.7.2's product. So
/// `fₛ = (fⱼ ∩ C) · fₘ` and not `fⱼ · (C · fₘ)`, and [`Both`](Clip::Both) is the variant that
/// keeps the two factors of the second bracket apart far enough to say so.
///
/// [`mask_intersect`] is the same distinction one step earlier, where two clips meet each other;
/// this one is where a clip meets the mark. ADR 0280 took the first, ADR 0355 the second for a
/// clip alone, and ADR 0363 the second for a clip beside a soft mask.
/// **Every variant carries the scratch buffer**, including the two that mask nothing at all, and
/// that is §11.6.2 rather than untidiness: a mark whose own portions share a device pixel is
/// composed in a buffer whether or not anything clips it, so the buffer cannot belong to the
/// clip's presence. [`Clip::scratch`] is what the composition asks, and the variant is what says
/// which factors it has to fold in.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Clip<'a> {
    /// Nothing masks the mark.
    Unclipped {
        /// Where a mark's own coverage is built when [`Exact::Shared`] asks for one.
        scratch: &'a Scratch,
    },
    /// §10.7.4's clipping region, on its own, with the buffer the composition needs.
    Region {
        /// The region's coverage.
        mask: &'a tiny_skia::Mask,
        /// Where the mark's own coverage is built before the two are composed.
        scratch: &'a Scratch,
    },
    /// A coverage that multiplies the mark's: §11.6.5's soft mask on its own, where there is
    /// no set to intersect and Table 136's `fₘ` is the whole of what masks the mark.
    Value {
        /// The soft mask's own values.
        value: &'a tiny_skia::Mask,
        /// Where a mark's own coverage is built when [`Exact::Shared`] asks for one.
        scratch: &'a Scratch,
    },
    /// §10.7.4's set and §11.6.5's value together, the product kept beside the value it was
    /// made from so that the mark can meet each as what it is.
    Both {
        /// The clip and the soft mask multiplied — what an ordinary draw is handed, and what
        /// [`intersected`] takes as the upper bound `C · S` of the composition.
        product: &'a tiny_skia::Mask,
        /// The soft mask's own values, over exactly `product`'s rows.
        value: &'a [u8],
        /// Where the mark's own coverage is built before the three are composed.
        scratch: &'a Scratch,
    },
}

impl<'a> Clip<'a> {
    /// The mask itself, for the callers that hand one to `tiny-skia` unexamined.
    pub(crate) fn mask(self) -> Option<&'a tiny_skia::Mask> {
        match self {
            Clip::Unclipped { .. } => None,
            Clip::Region { mask, .. }
            | Clip::Value { value: mask, .. }
            | Clip::Both { product: mask, .. } => Some(mask),
        }
    }

    /// Whether a soft mask's value multiplies the mark (§11.3.7.2), beside a clip or alone.
    pub(crate) fn carries_a_value(self) -> bool {
        match self {
            Clip::Unclipped { .. } | Clip::Region { .. } => false,
            Clip::Value { .. } | Clip::Both { .. } => true,
        }
    }

    /// Where a mark's own coverage is built before it meets anything.
    pub(crate) fn scratch(self) -> &'a Scratch {
        match self {
            Clip::Unclipped { scratch }
            | Clip::Region { scratch, .. }
            | Clip::Value { scratch, .. }
            | Clip::Both { scratch, .. } => scratch,
        }
    }

    /// The two factors a mark's own coverage is composed with: §10.7.4's set `C · S`, which is
    /// met by `min`, and §11.6.5's value `S` alone, which multiplies.
    ///
    /// [`Clip::Region`] is the case `S ≡ 1`: a clip with no soft mask beside it, where the
    /// value that multiplies the intersection is one everywhere and the arithmetic below
    /// reduces to `min(M, C)`. [`Clip::Value`] is the reverse — a value with no set to
    /// intersect — and it is the one an ordinary mark can leave to the library, because a
    /// product is what §11.3.7.2 asks for there.
    pub(crate) fn factors(self) -> (Option<&'a tiny_skia::Mask>, Option<&'a [u8]>) {
        match self {
            Clip::Unclipped { .. } => (None, None),
            Clip::Region { mask, .. } => (Some(mask), None),
            Clip::Value { value, .. } => (None, Some(value.data())),
            Clip::Both { product, value, .. } => (Some(product), Some(value)),
        }
    }

    /// The composition's three inputs, or `None` where there is no set to intersect with.
    fn composable(self) -> Option<(&'a tiny_skia::Mask, Option<&'a [u8]>, &'a Scratch)> {
        match self {
            Clip::Unclipped { .. } | Clip::Value { .. } => None,
            Clip::Region { mask, scratch } => Some((mask, None, scratch)),
            Clip::Both {
                product,
                value,
                scratch,
            } => Some((product, Some(value), scratch)),
        }
    }
}

/// The coverage buffer [`intersected`] builds a mark in, kept for the length of one band.
///
/// **It is a buffer rather than an allocation per mark because that is what it measures.**
/// `tiny-skia` will only take a mask of the pixmap's own size, so the buffer is a band's worth
/// of bytes; the corpus's heaviest clip page states 3554 clipped fills on one 612×792 page, and
/// allocating and zeroing one of these for each of them cost **+54% of that page's
/// rasterisation** where reusing one costs a twentieth of that. Only the pixels a mark can reach
/// are cleared, which is why the reuse is cheaper than the allocator's own zeroing rather than
/// merely equal to it.
///
/// One lives in each [`MaskCache`] — one per strip of a parallel render, which
/// is what keeps it out of any shared state — and the cell is borrowed for the length of a single
/// fill, which cannot nest.
///
/// [`MaskCache`]: crate::mask_cache::MaskCache
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    coverage: std::cell::RefCell<Vec<tiny_skia::Mask>>,
    /// [`crate::area`]'s accumulator, kept for the same reason and on the same terms: it grows
    /// to the largest mark the band holds and is cleared per mark, never allocated per mark.
    cells: std::cell::RefCell<crate::area::Buffers>,
    /// The width and height of the page whose band this is, which decides the converter a
    /// rectangle takes in every strip of it ([`rectangle_converter_reaches`], ADR 2116). `None`
    /// where no page was stated, and the surface drawn on is then taken as the page.
    page: Option<(u32, u32)>,
}

impl Scratch {
    /// The buffers for one band of a page `width` by `height` pixels.
    pub(crate) fn for_page(width: u32, height: u32) -> Self {
        Self {
            page: Some((width, height)),
            ..Self::default()
        }
    }

    /// The marks the band's fills declined to the library's converter since this was last
    /// asked ([`mask_fill`], ADR 2280).
    pub(crate) fn take_declined(&mut self) -> Vec<crate::area::UnionDecline> {
        self.cells.get_mut().take_declined()
    }

    /// The band's fills keep the marks they walk in `kept`, and read back what it holds: a
    /// four-component page's two halves share one (ADR 6421).
    pub(crate) fn keeping(&mut self, kept: Option<std::sync::Arc<crate::area::Kept>>) {
        self.cells.get_mut().keeping(kept);
    }
}

/// [`tiny_skia::PixmapMut::fill_path`], with the range applied to `paint.anti_alias` and
/// [`Clip::Region`] composed with the mark's own coverage by `min` rather than by a product.
pub(crate) fn fill(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    path: &tiny_skia::Path,
    paint: &tiny_skia::Paint<'_>,
    fill_rule: tiny_skia::FillRule,
    at: tiny_skia::Transform,
    clip: Clip<'_>,
) -> Result<(), CpuRasterError> {
    fill_as(
        pixmap,
        (path, &Exact::Unknown),
        paint,
        fill_rule,
        Place::surface(at),
        clip,
    )
}

/// [`fill`] of a mark `exact` says one of three things of — [`Exact::Unknown`]; a stroker's
/// outline that may cover a point twice, [`Exact::Outline`]; or the union of convex pieces a
/// folding curve's stroke is stated as, [`Exact::Pieces`] — with its vertices stated on the page's
/// grid before any converter sees them (ADR 2133). An outline and the pieces are filled under the
/// non-zero rule by their caller: an outline's inner contours are wound against its outer ones,
/// which the even-odd rule would hollow out, and every piece is wound the same way, so their union
/// is the set — it is what `stroke_path` fills an outline with.
///
/// The paint is moved by the surface's matrix here, which is the step `fill_path` takes with the
/// matrix it is handed before it draws under none: so a converter handed these vertices draws what
/// it drew from the matrix, and on a strip or a window draws the page's own pixels.
pub(crate) fn fill_stated(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    (path, exact): (&tiny_skia::Path, &Exact),
    paint: &tiny_skia::Paint<'_>,
    fill_rule: tiny_skia::FillRule,
    placed: crate::surface::Placed,
    clip: Clip<'_>,
) -> Result<(), CpuRasterError> {
    fill_as(
        pixmap,
        (path, exact),
        paint,
        fill_rule,
        Place::of(placed),
        clip,
    )
}

/// [`fill_stated`] of a shape whose paint is positioned on the surface already — an unsmoothed
/// image's samples, put one to a device pixel by `image::centres` — so that the paint is moved by
/// no matrix and only the shape is placed.
pub(crate) fn fill_positioned(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    path: &tiny_skia::Path,
    paint: &tiny_skia::Paint<'_>,
    fill_rule: tiny_skia::FillRule,
    placed: crate::surface::Placed,
    clip: Clip<'_>,
) -> Result<(), CpuRasterError> {
    let place = Place {
        paint: tiny_skia::Transform::identity(),
        ..Place::of(placed)
    };
    fill_as(
        pixmap,
        (path, &Exact::Unknown),
        paint,
        fill_rule,
        place,
        clip,
    )
}

/// Where a mark's geometry lands: the matrix onto the surface, and the matrix onto the grid the
/// surface lies on with the surface's corner there — the page's grid for a strip or a window of
/// it (ADR 2133).
///
/// # Why a converter is handed the page's matrix and not the surface's
///
/// A converter maps each vertex as `x·a + y·c + e` in `f32`, and every crossing [`crate::area`]
/// evaluates is a sum at the vertices' magnitude. Handed the surface's matrix, whose `e` and `f`
/// already hold the corner, it rounds those sums at the surface's magnitude rather than the
/// page's: the same real numbers, another binade, and a level of a pixel where a sum lies within
/// an `ulp` of a rounding step (ADR 0219). Handed the page's, it evaluates what the page drawn
/// whole evaluates and only moves the result by a whole number of pixels, which is exact; the
/// library's converter, whose fixed point is relative to its pixmap, is handed the page's vertices
/// with the corner taken off, as `tiny-skia`'s own tiler moves a path onto a tile.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    /// Onto the surface: what a paint is positioned by and what a bound on the surface is read
    /// from.
    at: tiny_skia::Transform,
    /// Onto the grid the surface lies on.
    grid: tiny_skia::Transform,
    /// The surface's first column and row on that grid.
    corner: (u32, u32),
    /// What the paint is moved by: the surface's matrix, as `fill_path` moves it, or none for a
    /// paint positioned on the surface already.
    paint: tiny_skia::Transform,
}

/// How the library's converter is handed a mark's vertices — [`Place::for_library`].
enum Library {
    /// The path under the surface's matrix, where the surface is its own grid: the call this
    /// backend has always made.
    Matrix,
    /// The vertices on the grid with the corner taken off, to be drawn under no matrix.
    Stated(tiny_skia::Path),
    /// Vertices the grid's matrix carries to no finite point, which the library would refuse.
    Nowhere,
}

impl Place {
    /// A surface that is its own grid, under `at`.
    pub(crate) fn surface(at: tiny_skia::Transform) -> Self {
        Self {
            at,
            grid: at,
            corner: (0, 0),
            paint: at,
        }
    }

    /// A mark placed by [`crate::surface::ToDevice::placed`].
    pub(crate) fn of(placed: crate::surface::Placed) -> Self {
        let at = crate::convert::transform(placed.at);
        Self {
            at,
            grid: crate::convert::transform(placed.page),
            corner: placed.corner,
            paint: at,
        }
    }

    /// How the library's converter is handed `path`.
    fn for_library(self, path: &tiny_skia::Path) -> Library {
        if self.corner == (0, 0) && self.paint == self.at {
            return Library::Matrix;
        }
        crate::surface::on_surface(path, self.grid, self.corner)
            .map_or(Library::Nowhere, Library::Stated)
    }
}

/// [`fill`] and [`fill_stated`], which differ only in what they know of the mark's shape and of
/// the grid its vertices are stated on.
fn fill_as(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    (path, exact): (&tiny_skia::Path, &Exact),
    paint: &tiny_skia::Paint<'_>,
    fill_rule: tiny_skia::FillRule,
    place: Place,
    clip: Clip<'_>,
) -> Result<(), CpuRasterError> {
    let mut paint = paint.clone();
    // The anti-aliasing the mark asked for goes to [`intersected`] wherever `crate::area` can
    // measure it, and the range withdraws it from the library's converter alone (ADR 2058): both
    // ranges are asked of the page's grid, as the page drawn whole asks them (ADRs 2133, 2166).
    let library = keep_anti_alias(paint.anti_alias, library_reaches(path, place, 0.0));
    paint.anti_alias = keep_anti_alias(paint.anti_alias, measurable(path, place.grid));
    // No guard in front of the call, and that is measured rather than assumed: `composable().is_some()`
    // here is exactly [`intersected`]'s own first two declines for an [`Exact::Unknown`] mark, and
    // adding it costs 13 000 instructions on ISO 32000-2's page 101 rather than saving any. One
    // call frame per fill is below what a page of text can measure.
    if intersected(pixmap, path, &paint, fill_rule, (place, exact), clip)? {
        return Ok(());
    }
    paint.anti_alias = library;
    // Drawn aliased, because the range withdrew its anti-aliasing or because none was asked: on
    // the page's grid (ADRs 5767, 5797).
    if !library {
        paint_aliased(pixmap, path, fill_rule, &paint, place, clip.mask())?;
        return Ok(());
    }
    match place.for_library(path) {
        Library::Matrix => pixmap.fill_path(path, &paint, fill_rule, place.at, clip.mask()),
        Library::Stated(stated) => {
            // The step `fill_path` takes with a matrix before it draws under none (trap 2).
            paint.shader.transform(place.paint);
            let none = tiny_skia::Transform::identity();
            pixmap.fill_path(&stated, &paint, fill_rule, none, clip.mask());
        }
        // `fill_path` draws nothing for such a path either.
        Library::Nowhere => {}
    }
    Ok(())
}

/// `path` under `fill_rule`, drawn aliased on the page's grid by [`aliased`] rather than by the
/// library's converter, whose edge clipper moves an edge that crosses a surface's first row
/// (ADR 5767).
fn paint_aliased(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    path: &tiny_skia::Path,
    fill_rule: tiny_skia::FillRule,
    paint: &tiny_skia::Paint<'_>,
    place: Place,
    mask: Option<&tiny_skia::Mask>,
) -> Result<(), CpuRasterError> {
    let extent = (pixmap.width(), pixmap.height());
    if let Some(runs) = aliased::runs(path, fill_rule, place.grid, place.corner, extent)? {
        aliased::paint(pixmap, &runs, paint, place.paint, mask);
    }
    Ok(())
}

/// [`fill`], for a mark `pdf_render::edge` says is axis-aligned rectangles on the device's own
/// grid — ISO 32000-2 §10.7.4 and §11.6.2.
///
/// `exact` is those rectangles, already on the surface; `path` is the same shape in the space
/// `place` maps from, and is what every branch below that is not the rectangle scan converter
/// falls back to. The two are the same mark stated twice, which is what lets this decline without the
/// caller having to know it did.
///
/// # Several rectangles are one object, and that is why they are one call
///
/// A path's subpaths are portions of one graphics object, and §11.6.2 says "\[p]ortions of an
/// object shall not be composited with one another". [`Exact::Several`] therefore carries the
/// invariant its own comment states — no two of its rectangles fall in one device pixel — so the
/// loop below composites each portion with the backdrop and none of them with each other, and the
/// result is the same mark the supersampled converter would have accumulated, measured exactly
/// instead of to a quarter. The fill rule stops mattering for the same reason the rectangles are
/// disjoint: every point lies in at most one of them, so `Winding` and `EvenOdd` select one set.
/// ADR 0583.
///
/// # And where they *do* share a pixel, the loop is the thing the clause forbids
///
/// [`Exact::Shared`] never reaches that loop. Its portions' areas are summed into one coverage
/// buffer by [`mask_shared_rectangles`] and the paint is blitted through it once, which is
/// [`intersected`] — one composition with the backdrop for the whole object, at each portion's own
/// exact area. The two requirements are independent and both are met there: §11.6.2 by the single
/// blit, §10.7.4's third sentence by the closed form. Where [`intersected`] declines, the mark
/// falls back to the one supersampled conversion rather than to the loop, because the loop would
/// composite the portions with one another. ADR 0590.
///
/// # Why a rectangle gets its own call, when `fill_path` would draw it
///
/// `tiny-skia`'s anti-aliased **path** scan converter supersamples four times per axis. An
/// axis-aligned edge looks the same to all four sub-rows, so it is measured four ways and answers
/// the same one: an edge's coverage comes out **rounded to a quarter of a pixel**, and to nothing
/// at all below an eighth. §10.7.4's third sentence is what that is on the wrong side of —
///
/// > The area covered by painted pixels shall always be at least as large as the area of the
/// > original shape.
///
/// — and the anti-aliasing departure §10.7.1's NOTE licenses does not reach it, because
/// "anti-aliasing gives the shape's area; coming out *under* it is a defect" is this tree's own
/// rule for telling the two apart (`doc/todo/_scan-conversion.md`).
///
/// `tiny_skia::PixmapMut::fill_rect` is the same library's **rectangle** scan converter, and it is
/// the clause's own arithmetic rather than a sampler: it walks the rectangle as one interior run,
/// four edges and four corners in 8.8 fixed point, giving each boundary pixel the product of its
/// two one-dimensional overlaps — which `pdf_render::edge` derives from §10.7.4's definition of a
/// pixel as `[i, i+1) × [j, j+1)`. So the nine pieces `doc/todo/11` item 7 priced are one call,
/// and the call is *cheaper* than the path it replaces rather than dearer: no supersampled
/// accumulation, no alpha-run buffer, and a `memset` for the interior. ADR 0476 has the
/// measurement.
///
/// # A composable clip goes the other way, and it has to
///
/// Where [`intersected`] applies, the mark's coverage is built into a buffer and met by `min`
/// rather than by a product (ADR 0355), so it cannot go through the library's rectangle call at
/// all. It is handed the rectangle instead — [`mask_fill`] writes the same closed form into that
/// buffer — and **the alternative is not "keep the quantum there", it is a broken clause**: a mark
/// painted at its exact area under a region still measured to a quarter differs from the same mark
/// unclipped by up to 26 levels of 255, where §10.7.4's own set identity `S ∩ C = S` says a clip
/// containing a mark takes nothing from it. `render-cpu/tests/all/clip_intersection.rs` measures
/// exactly that and is what caught it.
///
/// # A surface's edge is not a reason for a row to change
///
/// The library clips a rectangle to the surface before it walks it, and a rectangle with one row
/// left inside the surface takes a branch that states that row a level from the same row unclipped
/// — and a strip's edge is a surface's edge. ADR 0139 measured a cut across an axis-aligned edge
/// exact on the library's *path* converter; on this one it is not, so every rectangle is handed
/// over by [`surface_edge::fill_rect`], which gives the converter the rows a surface's edge leaves
/// few of in a surface with a row beyond that edge, where the rectangle is unclipped at them
/// (ADR 2084).
///
/// # The two things it does hand back
///
/// - **A mark past the range**, which is `fill`'s range rule: outside [`SUPERSAMPLED_LIMIT`] on
///   the page's grid or on the surface the library's rectangle converter is not asked, [`intersected`] measures the mark by
///   `crate::area` instead, and only a mark that declines too is drawn by the aliased converter.
/// - **A page or a surface past [`RECTANGLE_SURFACE_LIMIT`]**, where the library's rectangle call
///   is its supersampled converter in disguise: [`intersected`] writes the closed form into its
///   buffer instead, which is the construction a clipped rectangle already takes (ADR 2058) — on
///   every surface of such a page, so that a strip of it under the limit states its rectangles as
///   the page drawn whole does (ADR 2116).
/// - **A rectangle inside one device row**, which the library's converter states under its area
///   ([`Exact::holds_a_rectangle_inside_one_row`]): [`intersected`] writes the closed form for the
///   mark instead (ADR 2117).
/// - **Nothing else.** Every blend mode and every shader is safe, because `fill_rect_aa` and
///   `fill_path` hand their coverage to the *same* `RasterPipelineBlitter` — as alpha runs and as
///   one-pixel masks — so the composition each pixel receives is the same function of its
///   coverage. That is why this does not carry
///   [`crate::compose::carries_coverage_as_alpha`]'s condition, which is about a construction that
///   delivers coverage some other way.
pub(crate) fn fill_rectangles(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    (path, exact): (&tiny_skia::Path, &Exact),
    paint: &tiny_skia::Paint<'_>,
    place: Place,
    clip: Clip<'_>,
) -> Result<(), CpuRasterError> {
    let at = place.at;
    let mut paint = paint.clone();
    let asked = paint.anti_alias;
    let library = keep_anti_alias(paint.anti_alias, exact.usable_on(place.corner));
    paint.anti_alias = keep_anti_alias(paint.anti_alias, measurable(path, place.grid));
    if intersected(
        pixmap,
        path,
        &paint,
        tiny_skia::FillRule::Winding,
        (place, exact),
        clip,
    )? {
        return Ok(());
    }
    paint.anti_alias = library;
    // Drawn aliased, because the range withdrew its anti-aliasing or because none was asked: on
    // the page's grid (ADRs 5767, 5797).
    if !asked || (!library && !expressible(path, place.grid, 0.0)) {
        paint_aliased(
            pixmap,
            path,
            tiny_skia::FillRule::Winding,
            &paint,
            place,
            clip.mask(),
        )?;
        return Ok(());
    }
    if !paint.anti_alias || exact.portions_share_a_pixel() {
        pixmap.fill_path(path, &paint, tiny_skia::FillRule::Winding, at, clip.mask());
        return Ok(());
    }
    // The paint carries the transform the library would have applied to it. `fill_rect` reaches
    // its own scan converter only for an identity transform — with any other it builds a path and
    // goes back to the supersampled one — so the shape is stated on the device's grid and the
    // shader is moved there one call earlier, which is what [`intersected`] does for the same
    // reason. Trap 2 is what this costs to get wrong.
    paint.shader.transform(at);
    for rect in exact.iter() {
        surface_edge::fill_rect(pixmap, rect, &paint, clip.mask());
    }
    Ok(())
}

/// Draws `path` through a coverage buffer of this backend's own, ISO 32000-2 §10.7.4 and §11.6.2.
///
/// Its coverage meets the clip's `C · S` by `min` and is multiplied by `S` alone, where those
/// exist: what is composed is §8.5.4's effective shape times §11.3.7.2's mask shape.
///
/// Returns `false` where it declined, which leaves the caller's ordinary draw to run: this is a
/// substitution for one composition rather than a second scan converter, and everything it
/// cannot state it hands back rather than approximating.
///
/// # Two clauses ask for this and either one on its own is enough
///
/// **§8.5.4's clip meeting a mark**, which is what it was built for (ADR 0355): the library
/// multiplies the mask into the mark's coverage where the clause intersects two sets, so the mark's
/// own coverage has to exist somewhere the composition can reach before the paint is laid down.
/// That reason needs a clipping *region* — [`Clip::Region`] or [`Clip::Both`] — and it is declined
/// wherever the product already is the intersection.
///
/// **§11.6.2's portions of one object**, which is [`Exact::Shared`] (ADR 0590): a path stating
/// several rectangles two of which fall in one device pixel may not have those portions composited
/// with one another, so the whole object is one blit whatever masks it. That reason needs no clip
/// at all — an unclipped mark of this shape comes here too — and it is **not** declined by
/// [`is_a_set`], because the buffer is what the mark itself needs rather than what the clip's
/// arithmetic needs.
///
/// Where both hold, one buffer answers both: the portions are summed into it and the clip is
/// composed with the sum.
///
/// # Why a mark needs this and `tiny_skia::PixmapMut::fill_path` cannot give it
///
/// That method multiplies the mask into the mark's coverage, so a mark whose own boundary falls
/// in a pixel a clip boundary also crosses is painted at the product of two fractions. §10.7.4
/// asks for the *intersection of two sets of pixels* and §8.5.4 for the intersection of two
/// shapes — "\[t]he effective shape is the intersection of the object's intrinsic shape with the
/// clipping path; the source shape value shall be 0.0 outside this intersection" — and neither
/// lowers a value the clip admits. The whole argument for `min` over the product is
/// [`mask_intersect`]'s, unchanged: it is exact where the two boundaries coincide or nest, and
/// never below the product where they merely share a pixel, so it never moves away from the
/// clause's whole pixel.
///
/// # The closed form, and why the soft mask needs no third buffer
///
/// §8.5.4 puts the clip inside the object's shape and §11.3.7.2 puts the soft mask outside it,
/// so what is wanted is `min(M, C) · S` where `M` is the mark's own coverage. Multiplication by
/// a non-negative value is monotone, so it distributes over a minimum:
///
/// ```text
///   min(M, C) · S  =  min(M · S, C · S)  =  min(M · S, P)
/// ```
///
/// and `P` is the product this cache already holds for every other draw. So the composition
/// needs the soft mask's own rows and the product, never the clip's region by itself — and the
/// rounding costs nothing either, because rounding is monotone too and `min` therefore commutes
/// with it: `min(round(M·S), round(C·S))` is `round(min(M·S, C·S))` exactly.
///
/// # The three things it declines, each because the substitution would say something else
///
/// - **A clip that is already a set** — `P` either 0 or `S` at every pixel under the mark,
///   which for `S ≡ 1` is the plain "0 or 255". There the product *is* the intersection, pixel
///   for pixel, so the ordinary draw already carries the clause out and the cheaper path is
///   also the correct one. This is what keeps the cost off the pages that do not need it.
///
///   **With a soft mask the test is inexact in one direction, by less than half a level**, and
///   that is a bound rather than an observation. `P = round(C·S/255)` equals `S` for any
///   `C ≥ 255 − 127/S`, so a faint mask can read as a set where the clip is not one; but the
///   two compositions differ there by `S·(min(M,C) − M·C/255)/255`, which that same inequality
///   holds under `½` for every `M`. Half a level of 255 is below what an eight-bit raster can
///   hold, so declining costs the page nothing it could show.
/// - **A mark that is not anti-aliased**, whose coverage is 0 or 255 for the same reason.
/// - **`tiny_skia::BlendMode::Source`**, which is [`crate::compose::carries_coverage_as_alpha`]'s
///   exclusion and is excluded here for its own half of that reason: this construction delivers
///   the composed coverage as the *mask* of a fully covered run, and `tiny-skia` applies a mask by scaling
///   the source where it applies a path's coverage by interpolating towards the destination.
///   The two agree for every mode whose result has Porter-Duff's form — scaling a premultiplied
///   source by `c` and interpolating the blend by `c` are the same function there, which is
///   what `tiny_skia::BlendMode::should_pre_scale_coverage` says of the modes it names and what the
///   algebra says of the rest — and they part for Source, where the destination does not enter
///   the result at all. §11.4.6's knockout is the one place this backend states that mode.
fn intersected(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    path: &tiny_skia::Path,
    paint: &tiny_skia::Paint<'_>,
    fill_rule: tiny_skia::FillRule,
    (place, exact): (Place, &Exact),
    clip: Clip<'_>,
) -> Result<bool, CpuRasterError> {
    let at = place.at;
    if !crate::compose::carries_coverage_as_alpha(paint.anti_alias, paint.blend_mode) {
        return Ok(false);
    }
    let portions = exact.portions_share_a_pixel();
    let (admitted, value) = clip.factors();
    // §10.7.4's own reason, which is the third and the commonest: a mark that is not rectangles
    // is measured as area by [`crate::area`], and that measurement is a coverage buffer rather
    // than a run of alpha the library's converter hands its blitter. ADR 1082. Rectangles are
    // measured by the library's rectangle converter where it reaches every surface of the page,
    // and written by [`mask_rectangle`] into the buffer where it does not (ADRs 2058, 2116) and
    // where the converter's one-row branch would state a rectangle under its area (ADR 2117).
    let exactly = if exact.usable_on(place.corner) {
        !rectangle_converter_reaches(pixmap, clip.scratch())
            || exact.holds_a_rectangle_inside_one_row()
    } else {
        crate::area::region(
            path,
            place.grid,
            (pixmap.width(), pixmap.height()),
            place.corner,
        )
        .is_some()
    };
    // No clause is asking: there is no set to intersect, the mark is not several portions in one
    // pixel, and its own coverage is one the library already states exactly. A soft mask alone is
    // in here, and correctly — §11.3.7.2 asks for the product the library already applies.
    if admitted.is_none() && !portions && !exactly {
        return Ok(false);
    }
    // `tiny-skia` draws nothing at all through a mask of another size, so a mismatch is left to
    // the ordinary call, which answers it the same way it does today.
    if admitted.is_some_and(|admitted| {
        admitted.width() != pixmap.width() || admitted.height() != pixmap.height()
    }) {
        return Ok(false);
    }
    // A soft mask's rows are laid out over the surface's, so a length that disagrees is a
    // pairing this cannot make; declining draws the mark the way it was drawn before.
    let samples = (pixmap.width() as usize).saturating_mul(pixmap.height() as usize);
    if value.is_some_and(|value| value.len() != samples) {
        return Ok(false);
    }
    let Some(reach) = reached_pixels(path, at, pixmap.width(), pixmap.height()) else {
        return Ok(false);
    };
    if reach.rect().is_none() {
        return Ok(false);
    }
    // The pixels the mark can reach, as bands of rows each held to the path's own columns there:
    // what is cleared, composed and drawn below is these, never the whole box (ADR 5229).
    let banded = banded(path, at, reach);
    let bands = banded.as_deref().unwrap_or(std::slice::from_ref(&reach));
    // Where the clip is already a set of pixels the product *is* the intersection, so the ordinary
    // draw carries the clause out and the cheaper path is also the correct one — unless §11.6.2 or
    // §10.7.4 is what wants the buffer, in which case no property of the clip can answer for it.
    if !portions
        && !exactly
        && admitted.is_some_and(|admitted| {
            bands
                .iter()
                .all(|&band| is_a_set(admitted, value, band, pixmap.width()))
        })
    {
        return Ok(false);
    }
    let scratch = clip.scratch();
    let Ok(mut cells) = scratch.cells.try_borrow_mut() else {
        // A fill cannot nest inside another fill, so this is unreachable; declining is the
        // answer that draws the mark anyway if it ever stops being.
        return Ok(false);
    };
    let Ok(mut held) = scratch.coverage.try_borrow_mut() else {
        // A fill cannot nest inside another fill, so this is unreachable; declining is the
        // answer that draws the mark anyway if it ever stops being.
        return Ok(false);
    };
    // A buffer **per surface size**, and that is a measurement rather than tidiness. One buffer
    // was enough while this construction answered a clip alone; once §10.7.4's reason brought
    // every general mark here, a page drawing into pixmaps of more than one extent — a
    // transparency group has its own — discarded the held buffer and allocated another at every
    // change, and `tiny_skia::Mask::new` zeroes. On `issue840.pdf` page 1 that was **361
    // allocations per rasterisation and 22% of it**, measured under callgrind, and keeping the
    // bytes and reshaping them moved the same cost into `Vec::resize`'s own zeroing rather than
    // removing it. [`COVERAGE_BUFFERS`] is what removes it. ADR 1082.
    let extent = (pixmap.width(), pixmap.height());
    let Some(coverage) = buffer_for(&mut held, extent) else {
        return Ok(false);
    };
    let stride = pixmap.width() as usize;
    // Only what this mark can reach is cleared and composed. The rest of the buffer holds the
    // last mark's coverage and is never read: the bands contain every pixel the path can reach,
    // so the mark is zero outside them, and the rectangles drawn through it below are the bands.
    for band in bands {
        for row in band.rows() {
            let (from, until) = band.span(row, stride);
            if let Some(row) = coverage.data_mut().get_mut(from..until) {
                row.fill(0);
            }
        }
    }
    mask_fill(
        coverage,
        &mut cells,
        path,
        fill_rule,
        paint.anti_alias,
        (place, exact),
    )?;
    for &band in bands {
        compose(
            coverage,
            (admitted.map(tiny_skia::Mask::data), value),
            band,
            stride,
        );
    }
    // The composed coverage is now the mask, so what is drawn through it is a run of whole
    // pixels — §10.7.4's own construction for a mark it cannot measure, and the shape whose
    // coverage cannot enter the product a second time. The paint carries the transform the
    // library would have applied to it: `fill_path` transforms the shader and then draws with
    // an identity transform, and this is that same step performed one call earlier so that the
    // rectangle can be stated on the device's own grid. Trap 2 is what it would cost to get
    // wrong, and `clip_intersection.rs` is the scene that watches it.
    let mut paint = paint.clone();
    paint.shader.transform(place.paint);
    paint.anti_alias = false;
    for rect in bands.iter().filter_map(|band| band.rect()) {
        pixmap.fill_rect(
            rect,
            &paint,
            tiny_skia::Transform::identity(),
            Some(coverage),
        );
    }
    Ok(true)
}

/// Meets the mark's own coverage with §10.7.4's set by `min` and §11.6.5's value by a product —
/// [`intersected`]'s closed form `min(M · S, C · S)`, over the rows the mark reaches.
///
/// `bound` is `C · S`, the product the cache already holds, and `value` is `S` alone; either may be
/// absent, and where both are the mark keeps its own coverage, which is §11.6.2's case — its
/// portions were summed in the buffer and nothing masks them.
fn compose(
    coverage: &mut tiny_skia::Mask,
    (bound, value): (Option<&[u8]>, Option<&[u8]>),
    reach: Reach,
    stride: usize,
) {
    let mark = coverage.data_mut();
    for row in reach.rows() {
        let (from, until) = reach.span(row, stride);
        let Some(mark) = mark.get_mut(from..until) else {
            continue;
        };
        // Unreachable for either factor: both were checked against the surface's own dimensions
        // in the caller and this span was taken from those. Skipping the row rather than composing
        // without a factor keeps the mark from being painted at more than the mask admits.
        let bound = match bound {
            None => None,
            Some(bound) => match bound.get(from..until) {
                Some(row) => Some(row),
                None => continue,
            },
        };
        let value = match value {
            None => None,
            Some(value) => match value.get(from..until) {
                Some(row) => Some(row),
                None => continue,
            },
        };
        // Four arms rather than a pair of `unwrap_or(255)`s per pixel, because the composition is
        // one byte of arithmetic and a branch inside the loop would be most of it.
        match (bound, value) {
            (None, None) => {}
            (Some(bound), None) => {
                for (mark, &bound) in mark.iter_mut().zip(bound) {
                    *mark = (*mark).min(bound);
                }
            }
            (None, Some(value)) => {
                for (mark, &value) in mark.iter_mut().zip(value) {
                    *mark = scaled(*mark, value);
                }
            }
            (Some(bound), Some(value)) => {
                for ((mark, &bound), &value) in mark.iter_mut().zip(bound).zip(value) {
                    *mark = scaled(*mark, value).min(bound);
                }
            }
        }
    }
}

/// How many coverage buffers of different extents one [`Scratch`] keeps.
///
/// Two, because the alternation this bounds is between a surface and the transparency group
/// drawn into a pixmap of its own — a two-cycle — and every buffer is a whole strip of bytes.
/// A third size evicts the older of the two and pays one zeroing; a page that really states
/// three extents in a cycle pays what one buffer paid for every one of them.
const COVERAGE_BUFFERS: usize = 2;

/// The buffer of `extent`, allocated on its first use and kept — see [`COVERAGE_BUFFERS`].
///
/// The most recently used is first, so the linear search over two entries is one comparison in
/// the common case and the eviction takes the one that has waited longest.
fn buffer_for(
    held: &mut Vec<tiny_skia::Mask>,
    (width, height): (u32, u32),
) -> Option<&mut tiny_skia::Mask> {
    if let Some(index) = held
        .iter()
        .position(|mask| mask.width() == width && mask.height() == height)
    {
        held.swap(0, index);
    } else {
        if held.len() >= COVERAGE_BUFFERS {
            held.pop();
        }
        held.insert(0, tiny_skia::Mask::new(width, height)?);
    }
    held.first_mut()
}

/// The pixels a mark drawn under `at` can reach, clamped to a raster `width` by `height`.
///
/// Rounded outwards and grown by a pixel, for the reason `Band::covering` takes one: the extent
/// comes from control points and the coverage from the scan converter, and a mark must not lose
/// ink to this rectangle. `None` where the transform states no rectangle at all, or where the
/// mark falls outside the raster entirely.
fn reached_pixels(
    path: &tiny_skia::Path,
    at: tiny_skia::Transform,
    width: u32,
    height: u32,
) -> Option<Reach> {
    let bounds = path.bounds().transform(at)?;
    let left = clamped(bounds.left() - 1.0, width);
    let top = clamped(bounds.top() - 1.0, height);
    let right = clamped(bounds.right() + 1.0, width);
    let bottom = clamped(bounds.bottom() + 1.0, height);
    (left < right && top < bottom).then_some(Reach {
        left,
        top,
        right,
        bottom,
    })
}

/// Rows in one band of [`banded`]: a mark no taller than this is drawn over its whole reach.
const BAND_ROWS: u32 = 16;

/// `reach` cut into bands of [`BAND_ROWS`] rows, each held to the columns `path` drawn under `at`
/// can reach in those rows; `None` where the mark is one band tall or its geometry is not finite,
/// and the caller draws over `reach` whole.
///
/// # Why
///
/// A mark drawn through a coverage buffer cost its bounding box three times over — the buffer
/// cleared, the clip composed, the rectangle drawn — and a thin diagonal's box grows as the square
/// of its length while the pixels it covers grow as the length. `GHOSTSCRIPT-695040-0.zip-99`
/// strokes 25 610 lines across its whole page and drew for more than fifteen minutes at 1:1 that
/// way (ADR 5229). A band is a rectangle like the reach, so each is cleared, composed and drawn
/// exactly as the reach was; what the band leaves out holds no coverage, so no level changes.
///
/// # Why a band contains every pixel the mark reaches
///
/// A point inside a closed boundary has the boundary on its left and its right on the same
/// horizontal line, so a row's covered pixels lie between the boundary's own extremes in it. The
/// extremes are taken from the lines [`hull_lines`] states, which contain every curve's convex
/// hull, over the band's rows grown by one on each side, and the columns are grown by one — the
/// margin [`reached_pixels`] gives the reach for the same reason: the coverage comes from a
/// converter and the extent from control points, and a mark must not lose ink to a rectangle.
fn banded(path: &tiny_skia::Path, at: tiny_skia::Transform, reach: Reach) -> Option<Vec<Reach>> {
    let rows = reach.bottom.saturating_sub(reach.top);
    if rows <= BAND_ROWS {
        return None;
    }
    let mut extents = vec![(f32::INFINITY, f32::NEG_INFINITY); rows.div_ceil(BAND_ROWS) as usize];
    let first_row = f32_of(reach.top as usize);
    let mut finite = true;
    hull_lines(path, at, |from, to| {
        finite &= take_extent(&mut extents, first_row, from, to);
    });
    if !finite {
        return None;
    }
    let mut bands = Vec::with_capacity(extents.len());
    let mut top = reach.top;
    for (low, high) in extents {
        let bottom = top.saturating_add(BAND_ROWS).min(reach.bottom);
        if low <= high {
            let left = clamped(low - 1.0, reach.right).max(reach.left);
            let right = clamped(high + 1.0, reach.right);
            if left < right {
                bands.push(Reach {
                    left,
                    top,
                    right,
                    bottom,
                });
            }
        }
        top = bottom;
    }
    Some(bands)
}

/// Widens the extent of every band whose rows, grown by one on each side, the line from `from`
/// to `to` crosses, by the columns it crosses them at; `false` for a line that is not finite.
fn take_extent(
    extents: &mut [(f32, f32)],
    first_row: f32,
    from: tiny_skia::Point,
    to: tiny_skia::Point,
) -> bool {
    if !(from.x.is_finite() && from.y.is_finite() && to.x.is_finite() && to.y.is_finite()) {
        return false;
    }
    let band = f32_of(BAND_ROWS as usize);
    let (upper, lower) = if from.y <= to.y {
        (from, to)
    } else {
        (to, from)
    };
    let first = ((upper.y - first_row - 1.0) / band).floor() - 1.0;
    let last = ((lower.y - first_row + 1.0) / band).floor();
    let count = extents.len();
    let rise = lower.y - upper.y;
    for (offset, extent) in extents
        .iter_mut()
        .enumerate()
        .take(band_index(last, count).saturating_add(1))
        .skip(band_index(first, count))
    {
        let top = first_row + f32_of(offset) * band - 1.0;
        let bottom = top + band + 2.0;
        let (above, below) = (upper.y.max(top), lower.y.min(bottom));
        if above > below {
            continue;
        }
        let (a, b) = if rise > 0.0 {
            let at = |y: f32| {
                let share = ((y - upper.y) / rise).clamp(0.0, 1.0);
                upper.x + (lower.x - upper.x) * share
            };
            (at(above), at(below))
        } else {
            (upper.x, lower.x)
        };
        extent.0 = extent.0.min(a.min(b));
        extent.1 = extent.1.max(a.max(b));
    }
    true
}

/// A band's index from its floored quotient, held inside `0..=count`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is whole and is clamped into 0..=count as a float before the cast, and a \
              band count is a raster's rows over sixteen, far inside f32's exact range"
)]
fn band_index(value: f32, count: usize) -> usize {
    if value.is_nan() || value <= 0.0 {
        return 0;
    }
    value.min(f32_of(count)) as usize
}

/// Hands `line` straight lines whose union contains `path` drawn under `at`: its own lines, every
/// subpath closed as a fill closes it, and for each curve the lines between every pair of its
/// control points — the edges of every polygon its convex hull can be, so the hull's extent in
/// any band of rows is theirs.
fn hull_lines(
    path: &tiny_skia::Path,
    at: tiny_skia::Transform,
    mut line: impl FnMut(tiny_skia::Point, tiny_skia::Point),
) {
    let mapped = |point: tiny_skia::Point| {
        let mut point = point;
        at.map_point(&mut point);
        point
    };
    let mut start = tiny_skia::Point::zero();
    let mut current = start;
    let mut open = false;
    for segment in path.segments() {
        match segment {
            tiny_skia::PathSegment::MoveTo(point) => {
                if open {
                    line(current, start);
                }
                open = true;
                start = mapped(point);
                current = start;
            }
            tiny_skia::PathSegment::LineTo(point) => {
                let point = mapped(point);
                line(current, point);
                current = point;
            }
            tiny_skia::PathSegment::QuadTo(control, point) => {
                let (control, point) = (mapped(control), mapped(point));
                for (a, b) in [(current, control), (control, point), (current, point)] {
                    line(a, b);
                }
                current = point;
            }
            tiny_skia::PathSegment::CubicTo(first, second, point) => {
                let (first, second, point) = (mapped(first), mapped(second), mapped(point));
                for (a, b) in [
                    (current, first),
                    (current, second),
                    (current, point),
                    (first, second),
                    (first, point),
                    (second, point),
                ] {
                    line(a, b);
                }
                current = point;
            }
            tiny_skia::PathSegment::Close => {
                line(current, start);
                current = start;
                open = false;
            }
        }
    }
    if open {
        line(current, start);
    }
}

/// `value` as a whole number of pixels inside `0..=limit`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "the value is clamped into 0..=limit as a float before the cast back, so it is \
              non-negative and whole; a raster's own dimension is far inside f32's exact range \
              and [`SUPERSAMPLED_LIMIT`] is the bound that says so"
)]
fn clamped(value: f32, limit: u32) -> u32 {
    if value.is_nan() {
        return 0;
    }
    value.floor().clamp(0.0, limit as f32) as u32
}

/// A rectangle of whole pixels, right and bottom exclusive.
#[derive(Clone, Copy, Debug)]
struct Reach {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Reach {
    /// Every pixel of a buffer this wide and this tall.
    ///
    /// A mark reaches the pixels its path covers; a group's raster covers the band it was
    /// accumulated over, so [`intersect_group`] asks for that band whole. `None` for an empty
    /// one, which has nothing to compose.
    fn whole(width: u32, height: u32) -> Option<Self> {
        (width > 0 && height > 0).then_some(Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        })
    }

    /// The rows it covers.
    fn rows(self) -> std::ops::Range<u32> {
        self.top..self.bottom
    }

    /// Where `row` starts and ends in a buffer of `stride` pixels per row.
    fn span(self, row: u32, stride: usize) -> (usize, usize) {
        let start = (row as usize).saturating_mul(stride);
        (
            start.saturating_add(self.left as usize),
            start.saturating_add(self.right as usize),
        )
    }

    /// The same rectangle as `tiny-skia` states one, or `None` where it will not have it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a raster's own dimension, far inside f32's exactly representable range"
    )]
    fn rect(self) -> Option<tiny_skia::Rect> {
        tiny_skia::Rect::from_ltrb(
            self.left as f32,
            self.top as f32,
            self.right as f32,
            self.bottom as f32,
        )
    }
}

/// Two eight-bit coverages multiplied, rounded.
///
/// **One function rather than two copies, because the agreement is load-bearing.**
/// `MaskCache::combine` builds the clip × soft-mask product with this, and [`intersected`]
/// scales the mark's own coverage by the same soft mask before taking the minimum of the two.
/// A minimum commutes with a monotone rounding, so `min(round(M·S), round(C·S))` is
/// `round(min(M, C)·S)` exactly — and only while both sides round the same way. ADR 0363.
pub(crate) fn scaled(coverage: u8, value: u8) -> u8 {
    // 255 × 255 = 65 025 fits a `u16`, and the rounded quotient keeps a fully open pair open.
    let scaled = u16::from(coverage)
        .saturating_mul(u16::from(value))
        .saturating_add(127);
    u8::try_from(scaled / 255).unwrap_or(u8::MAX)
}

/// The shape a mark drawn in opaque white onto `own` leaves in its alpha, met with `clip` as one
/// mark's coverage is: §10.7.4's set by `min` and §11.6.5's value by a product, in the order
/// [`intersect_group`] states — `min(f, C) · S = min(f · S, C · S)`, the second factor being what
/// [`Clip::Both`] holds. `None` where `own` is not the clip's size, which no caller draws.
///
/// This is what lets a stroke whose portions are drawn by different constructions meet the
/// backdrop once, as ISO 32000-2 §11.6.2 asks of "\[p]ortions of an object" (ADR 3006).
pub(crate) fn own_coverage(own: &tiny_skia::Pixmap, clip: Clip<'_>) -> Option<tiny_skia::Mask> {
    let mut shape = tiny_skia::Mask::from_pixmap(own.as_ref(), tiny_skia::MaskType::Alpha);
    let (set, value) = clip.factors();
    if let Some(value) = value {
        if value.len() != shape.data().len() {
            return None;
        }
        for (sample, &value) in shape.data_mut().iter_mut().zip(value) {
            *sample = scaled(*sample, value);
        }
    }
    if let Some(set) = set {
        if set.data().len() != shape.data().len() {
            return None;
        }
        for (sample, &bound) in shape.data_mut().iter_mut().zip(set.data()) {
            *sample = (*sample).min(bound);
        }
    }
    Some(shape)
}

/// Whether the clip inside `admitted` is a set rather than a coverage, over `reach`.
///
/// `admitted` is `C · S` and `value` is `S`, so the clip is 0 or 1 exactly where the product is
/// 0 or `S`. With no soft mask beside it — `value` of `None`, `S ≡ 1` — that is the plain test
/// against 0 and 255 the clip's own mask answers.
///
/// The direction it is loose in, and its bound, are [`intersected`]'s first decline.
fn is_a_set(admitted: &tiny_skia::Mask, value: Option<&[u8]>, reach: Reach, stride: u32) -> bool {
    let data = admitted.data();
    reach.rows().all(|row| {
        let (from, until) = reach.span(row, stride as usize);
        let value = value.and_then(|value| value.get(from..until));
        data.get(from..until).is_none_or(|row| match value {
            None => row.iter().all(|&value| value == 0 || value == u8::MAX),
            Some(value) => row
                .iter()
                .zip(value)
                .all(|(&product, &value)| product == 0 || product == value),
        })
    })
}

/// §8.5.4's intersection of a **group's** shape with the clip at its blit, written into the
/// group's own raster (ISO 32000-2 §8.5.4, §10.7.4, §11.4.4).
///
/// [`intersected`] is this same composition for a mark whose coverage the caller rasterises;
/// this is it for a group, whose coverage has already been accumulated into `band` and needs no
/// second scan converter. §8.5.4 states the group case in its own sentence:
///
/// > Similarly, the shape of a transparency group (defined as the union of the shapes of its
/// > constituent objects) shall be influenced both by the clipping path in effect when each of
/// > the objects is painted
///
/// — and, the sentence goes on, by the one in effect at the time the group's results are
/// painted onto its backdrop. (The quotation stops where it does because the extraction in
/// `doc/md/` breaks that last word across a space, so the rest cannot be quoted verbatim.)
///
/// # What it may do this to, and what makes it exact
///
/// Table 139 returns a group's shape `f` and its alpha `α` separately and `band` holds one
/// number per pixel. The caller passes `alpha_is_shape` only for a group whose opacity is 1.0
/// everywhere (`pdf_render::Command::Group`'s field), where §11.3.7.1's `α = f × q` makes the
/// stored alpha the shape itself — so `min(α, C)` is the clause's intersection rather than an
/// estimate of it. Where the flag is false the group's `f` is not in this buffer at all and the
/// caller draws through the mask as before.
///
/// The soft mask beside the clip needs no third buffer, for [`intersected`]'s reason and by the
/// same identity: `min(f, C) · S = min(f · S, C · S) = min(f · S, P)`, with `P` the product the
/// cache already holds, and `min` commutes with the rounding because rounding is monotone.
///
/// # Why the colours are rescaled rather than the mask handed on
///
/// `band` is premultiplied, so lowering a pixel's alpha without lowering its colour would state
/// a colour brighter than its own alpha admits. Each channel is therefore scaled by `α′ / α`,
/// which is the group's *unpremultiplied* colour left exactly where it was — §11.4.4 changes a
/// group's shape here and not its colour. `α′ ≤ α` always, so nothing can overflow, and where
/// `α` is zero so is `α′` and the pixel is left alone.
///
/// Returns `false` where it declined, which leaves the caller's ordinary masked blit to run.
/// The one decline is [`intersected`]'s first and it is there for the same reason: where the
/// clip is already a set of pixels the product *is* the intersection, so the cheaper path is
/// also the correct one, and that is what keeps this pass off the pages that do not need it.
pub(crate) fn intersect_group(band: &mut [u8], clip: Clip<'_>) -> bool {
    let Some((admitted, value, _)) = clip.composable() else {
        return false;
    };
    let stride = admitted.width();
    let pixels = admitted.data().len();
    // A band whose bytes are not four per mask sample is a pairing this cannot make; declining
    // composites the group the way it was composited before.
    if band.len() != pixels.saturating_mul(4) {
        return false;
    }
    if value.is_some_and(|value| value.len() != pixels) {
        return false;
    }
    let Some(reach) = Reach::whole(stride, admitted.height()) else {
        return false;
    };
    if is_a_set(admitted, value, reach, stride) {
        return false;
    }
    for (index, sample) in band.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (Some(&bound), Some(&alpha)) = (admitted.data().get(index), sample.get(3)) else {
            continue;
        };
        if alpha == 0 {
            continue;
        }
        let soft = value.map_or(u8::MAX, |value| value.get(index).copied().unwrap_or(0));
        let composed = scaled(alpha, soft).min(bound);
        if composed == alpha {
            continue;
        }
        for channel in sample {
            // `channel ≤ alpha` holds for every premultiplied sample and `composed ≤ alpha`,
            // so the quotient is at most `composed` and the clamp is belt and braces rather
            // than arithmetic. Rounded, because the caller's blit rounds and a colour biased
            // down at every group boundary is what ADR 0418 measured the cost of.
            //
            // The divisor cannot be zero — `alpha == 0` was skipped above — and `checked_div`
            // rather than `/` because a division that cannot fail still has to say so.
            let scaled = u32::from(*channel)
                .saturating_mul(u32::from(composed))
                .saturating_add(u32::from(alpha) / 2)
                .checked_div(u32::from(alpha))
                .unwrap_or(0);
            *channel = u8::try_from(scaled).unwrap_or(u8::MAX).min(composed);
        }
    }
    true
}

/// [`tiny_skia::PixmapMut::stroke_path`], with the range applied to `paint.anti_alias`.
///
/// The outset is a whole width times the miter limit rather than the half-width the stroke
/// actually reaches: a miter join extends past the outline by the limit, and over-estimating
/// here costs a path within a hair of the bound its anti-aliasing and nothing else.
///
/// **A [`Clip::Region`] still meets this mark by a product, and what is left here is the residue
/// rather than the case.** Since ADR 0535 a stroke is drawn as the fill of its own outline
/// (`render_cpu::draw_stroked_outline`) and composes through [`fill`], and §10.7.4's substitutions
/// on a rule too thin for the raster to state are fills already. That outline is now taken for
/// every width down to `pdf_render::unmeasurable_width` (ADR 1102), so what still arrives here is
/// a stroke for which every one of those declined: `crate::compose::carries_coverage_as_alpha` answering
/// `false`, which is [`intersected`]'s own first decline as well and so loses no composition; a
/// transform with no thinnest line; or a path the stroker or the dasher refused, which draws
/// nothing here either. `doc/todo/11` item 4 carries what is left of the item.
pub(crate) fn stroke(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    path: &tiny_skia::Path,
    paint: &tiny_skia::Paint<'_>,
    style: &tiny_skia::Stroke,
    placed: crate::surface::Placed,
    clip: Clip<'_>,
) -> Result<(), CpuRasterError> {
    let mut paint = paint.clone();
    let outset = style.width * style.miter_limit.max(1.0);
    // The library's stroker keeps the surface's matrix (ADR 2149); its range is the page's
    // (ADR 2166).
    let place = Place::of(placed);
    paint.anti_alias = keep_anti_alias(paint.anti_alias, library_reaches(path, place, outset));
    // A hairline is drawn on the page's grid and clear of the surface's edges, where the library's
    // blitters would move it into the surface (ADR 5565).
    if hairline_edge::stroke(pixmap, path, &paint, style, place, clip.mask()) {
        return Ok(());
    }
    // Drawn aliased, because the range withdrew its anti-aliasing or because none was asked: the
    // library's own outline, converted on the page's grid (ADRs 5767, 5797). A width of zero is the
    // library's hairline, above.
    if !paint.anti_alias && style.width > 0.0 {
        let scale = tiny_skia::PathStroker::compute_resolution_scale(&place.at);
        let dashed = match &style.dash {
            Some(dash) => path.dash(dash, scale),
            None => Some(path.clone()),
        };
        // A path the dasher or the stroker refuses is drawn by neither here nor by the library.
        if let Some(outline) = dashed.and_then(|dashed| dashed.stroke(style, scale)) {
            paint_aliased(
                pixmap,
                &outline,
                tiny_skia::FillRule::Winding,
                &paint,
                place,
                clip.mask(),
            )?;
        }
        return Ok(());
    }
    pixmap.stroke_path(path, &paint, style, place.at, clip.mask());
    Ok(())
}

/// Whether [`mask_fill`] would write a whole pixel's coverage at **every** pixel of a mask this
/// size — so that filling it produces [`u8::MAX`] throughout and intersecting it changes nothing.
///
/// ISO 32000-2 §10.7.4 states a clipping region as "the set of pixels that would be included by a
/// fill operation", so a clip whose fill would include every pixel of the band is the whole band as
/// a set, and a chain step stating it states nothing. Declining that step is not an approximation
/// of the chain — no scan conversion is reused and none is shifted, which is what separates this
/// from [`doc/todo/40`](../../../doc/todo/40-mask-chain-crop.md)'s reuse of a *parent's* rows and
/// keeps ADR 0219's arithmetic out of it entirely.
///
/// The answer lives here rather than beside its caller because it is a claim about what
/// [`mask_fill`] writes, and the two would otherwise drift. On [`mask_rectangle`]'s branch it is
/// arithmetic: the interior run spans every column and every row, both boundary columns fall
/// outside that run, and each row's overlap is a whole pixel — so the level written is
/// `expressible_coverage(1.0)`, which is 255.
///
/// # Why it does not ask [`Exact::usable`], which is where most of what it finds is
///
/// A rectangle **outside** [`SUPERSAMPLED_LIMIT`] does not take that branch: `mask_fill` sends it
/// to `tiny-skia`'s converter with anti-aliasing off, because the library's fixed point cannot hold
/// the coordinate. **Every pixel is still inside the rectangle**, which is the only thing this
/// predicate claims — and a page-covering clip stated as a rectangle thousands of pages across is
/// what the corpus's worst page wraps every one of its 3551 chains in, so restricting this to the
/// expressible range would decline one step in three of what it finds.
///
/// Answering from the rectangle rather than from the converter is also the more defensible of the
/// two: §10.7.4 defines the region as "the set of pixels that would be included by a fill
/// operation", and for a rectangle containing the mask that set is every pixel by containment,
/// whatever a scan converter that cannot express the coordinate would have produced.
/// `a_rectangle_beyond_the_expressible_range_still_fills_every_pixel` pins that the two agree here
/// today, so this is a saving rather than a correction.
///
/// [`Exact::Several`] and [`Exact::Shared`] are declined rather than unioned: their rectangles are
/// portions of one path, and whether their union covers a pixel is a question about *area* that
/// [`mask_shared_rectangles`] answers by summing. A cheap containment test cannot stand in for it.
pub(crate) fn admits_every_pixel(exact: &Exact, (width, height): (u32, u32)) -> bool {
    // `pdf_render::device_rectangles` produces this variant only for a rectangle whose corners are
    // finite and whose sides are positive, so the four comparisons below are the whole question.
    let Exact::One(rect) = exact else {
        return false;
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a mask's own extent, which `rasterize` bounds by MAX_EXTENT = 2^24, and every \
                  integer below that is exact in f32"
    )]
    let (right, bottom) = (width as f32, height as f32);
    rect.left() <= 0.0 && rect.top() <= 0.0 && rect.right() >= right && rect.bottom() >= bottom
}

/// [`tiny_skia::Mask::fill_path`], with the range applied to `anti_alias`.
///
/// `exact` is the device rectangle `pdf_render::device_rectangle` says this path is, where it says
/// so, and it is the same substitution [`fill_rectangles`] makes for a mark: §10.7.4 says the
/// clipping region "consists of the set of pixels that would be included by a fill operation", so a
/// rectangular clip is scan-converted by the rule a rectangular fill is. **The two have to agree or
/// the identity `S ∩ C = S` breaks**: a mark painted at its exact area under a region measured to a
/// quarter is drawn at the quarter, which is 26 levels of 255 at a boundary pixel and is what
/// `render-cpu/tests/all/clip_intersection.rs` measures. ADR 0476.
///
/// [`Exact::Shared`] goes to [`mask_shared_rectangles`] instead, because a pixel two portions reach
/// is covered by their *sum* and taking the larger of the two would understate it.
///
/// A mark's coverage written into `mask`, measured where `place` says: on the grid the surface
/// lies on, and written at the surface's corner there — a band's, a strip's or a window's — so
/// that a clip's region is the page's wherever it is drawn (ADRs 2133, 2148).
pub(crate) fn mask_fill(
    mask: &mut tiny_skia::Mask,
    cells: &mut crate::area::Buffers,
    path: &tiny_skia::Path,
    fill_rule: tiny_skia::FillRule,
    anti_alias: bool,
    (place, exact): (Place, &Exact),
) -> Result<(), CpuRasterError> {
    let at = place.at;
    let library = keep_anti_alias(anti_alias, library_reaches(path, place, 0.0));
    if library && exact.usable_on(place.corner) {
        let floor = owed_a_floor(exact.iter());
        match exact {
            Exact::Shared(rectangles) => mask_shared_rectangles(mask, rectangles, floor),
            _ => {
                for rect in exact.iter() {
                    mask_rectangle(mask, rect, floor);
                }
            }
        }
        return Ok(());
    }
    // Everything that is not rectangles — a glyph, a curve, a diagonal, a stroke's outline — is
    // measured as area rather than supersampled, which is ADR 1082 and §10.7.4's "not rounded to
    // device pixel boundaries", and measured wherever it lies, because the range above is the
    // library's arithmetic and not this one's (ADR 2058). The library's converter is what draws a
    // mark [`crate::area`] declines — one past its cell budget or past [`MEASURED_LIMIT`], one the
    // transform states no bounds for — and it draws it aliased where the range withdrew its
    // anti-aliasing. A folding stroke's pieces, which overlap one another almost everywhere, are
    // measured from their union's boundary, which is the non-zero rule's set (ADR 2122); a mark
    // the union declines is kept in `cells`, which mark and why, for the draw's caller to say
    // (ADR 2280).
    let extent = (mask.width(), mask.height());
    if matches!(exact, Exact::Pieces) {
        if keep_anti_alias(anti_alias, measurable(path, place.grid))
            && fill_rule == tiny_skia::FillRule::Winding
            && let Some(region) = crate::area::region(path, place.grid, extent, place.corner)
        {
            match crate::area::fill_union(
                cells,
                mask.data_mut(),
                (extent.0, region),
                path,
                place.grid,
            ) {
                Ok(()) => return Ok(()),
                Err(declined) => cells.keep(declined),
            }
        }
    } else if keep_anti_alias(anti_alias, measurable(path, place.grid))
        && let Some(region) = crate::area::region(path, place.grid, extent, place.corner)
        && crate::area::fill(
            cells,
            mask.data_mut(),
            (extent.0, region),
            (path, matches!(exact, Exact::Outline)),
            fill_rule,
            place.grid,
        )
    {
        return Ok(());
    }
    // A region drawn aliased, because the range withdrew its anti-aliasing or because none was
    // asked, is a fill's region there, on the page's grid (ADRs 5767, 5797).
    if !library {
        if let Some(runs) = aliased::runs(path, fill_rule, place.grid, place.corner, extent)? {
            aliased::cover(mask, &runs);
        }
        return Ok(());
    }
    match place.for_library(path) {
        Library::Matrix => mask.fill_path(path, fill_rule, library, at),
        Library::Stated(stated) => {
            mask.fill_path(
                &stated,
                fill_rule,
                library,
                tiny_skia::Transform::identity(),
            );
        }
        // `Mask::fill_path` draws nothing for such a path either.
        Library::Nowhere => {}
    }
    Ok(())
}

/// Writes the coverage of portions two of which fall in one device pixel — ISO 32000-2 §11.6.2
/// and §10.7.4.
///
/// # What a shared pixel is covered by, and why it is a sum
///
/// The rectangles are portions of **one** object, so the mark covers a pixel by the area of their
/// union there — not by the union function §11.3.7.3 applies to two *objects*, which is what
/// compositing them one at a time would perform and what §11.6.2 forbids. `pdf_render::edge`
/// guarantees their interiors are pairwise disjoint, so the area of the union is the **sum** of the
/// areas and no inclusion-exclusion term survives. It is capped at the whole pixel, which the
/// disjointness makes arithmetic rather than a clamp against a mistake.
///
/// # Two passes, because a sum of two roundings is not the rounding of a sum
///
/// The first pass writes each portion at its own exact area, which is the whole answer for every
/// pixel only one of them reaches — the great majority, since two portions meet along a boundary
/// and part everywhere else — and it keeps [`mask_rectangle`]'s interior *run*, without which
/// asking the closed form per pixel costs a third of a page's rasterisation (ADR 0476).
///
/// The second pass revisits exactly the pixels two footprints have in common and writes the sum
/// there, computed in one addition and rounded once. Accumulating the first pass's rounded levels
/// instead would be a level or two out per pixel, and the whole subject of this construction is a
/// coverage that is not rounded away; the pixels it costs anything on are bounded by the portions'
/// shared boundary rather than by their area.
///
/// The pairwise walk is `pdf_render::share_a_device_pixel`'s own question asked a second time, and
/// it is quadratic in a count `pdf_render::RECTANGLES_PER_PATH` bounds.
fn mask_shared_rectangles(mask: &mut tiny_skia::Mask, rectangles: &[tiny_skia::Rect], floor: bool) {
    for rect in rectangles {
        mask_rectangle(mask, *rect, floor);
    }
    for (index, rect) in rectangles.iter().enumerate() {
        for other in rectangles
            .get(index.saturating_add(1)..)
            .unwrap_or_default()
        {
            mask_summed_pixels(mask, rectangles, (*rect, *other), floor);
        }
    }
}

/// Writes every portion's total coverage into the whole device pixels `a` and `b` both reach.
///
/// Every portion's and not only these two: a third can reach the same pixel, and the sum is the
/// answer for all of them at once. Writing it rather than adding to what is there is what makes it
/// one rounding, and taking the larger of the two keeps [`mask_rectangle`]'s "on top of existing
/// data" contract — the sum is at least as large as any single portion's, so the two agree.
fn mask_summed_pixels(
    mask: &mut tiny_skia::Mask,
    rectangles: &[tiny_skia::Rect],
    (a, b): (tiny_skia::Rect, tiny_skia::Rect),
    floor: bool,
) {
    let (width, height) = (mask.width(), mask.height());
    let stride = width as usize;
    let left = clamped(a.left().floor().max(b.left().floor()), width) as usize;
    let right = clamped(a.right().ceil().min(b.right().ceil()), width) as usize;
    let top = clamped(a.top().floor().max(b.top().floor()), height) as usize;
    let bottom = clamped(a.bottom().ceil().min(b.bottom().ceil()), height) as usize;
    if left >= right || top >= bottom {
        return;
    }
    for row in top..bottom {
        for column in left..right {
            let covered: f32 = rectangles
                .iter()
                .map(|rect| {
                    pdf_render::rectangle_coverage(area_of(*rect), f32_of(column), f32_of(row))
                })
                .sum();
            if covered <= 0.0 {
                continue;
            }
            let level = stated(covered.min(1.0), floor);
            if let Some(byte) = mask
                .data_mut()
                .get_mut(row.saturating_mul(stride).saturating_add(column))
            {
                *byte = (*byte).max(level);
            }
        }
    }
}

/// Whether a mark made of `rectangles` is owed §10.7.4's floor: no pixel of any of them reaches
/// one level of 255, so rounding each to nearest would paint nothing at all — ISO 32000-2 §10.7.4,
/// ADR 0419, ADR 1374.
///
/// The clause's purpose is stated of a **shape**:
///
/// > This ensures that no shape ever disappears as a result of unfavourable placement relative to
/// > the device pixel grid, as might happen with other possible scan conversion rules.
///
/// A rectangle whose largest pixel shows it has not disappeared, and lifting its boundary slivers
/// to a level paints what it does not cover — on a page drawn at 150 dpi, `45.6 · 150/72` is
/// `94.99999` in `f32`, and a floor on that ten-thousandth of a column stated a whole column of
/// ink outside a redacted square's edge that the same square drawn whole does not have. So the
/// floor is asked once per mark: a shape too small to show is lifted, and every other shape's
/// pixels are rounded to their own level.
fn owed_a_floor(rectangles: impl Iterator<Item = tiny_skia::Rect>) -> bool {
    let mut owed = false;
    for rect in rectangles {
        let largest =
            largest_overlap(rect.left(), rect.right()) * largest_overlap(rect.top(), rect.bottom());
        if pdf_render::expressible_coverage(largest) <= largest {
            return false;
        }
        owed = true;
    }
    owed
}

/// The longest stretch of `[low, high)` any one unit interval `[i, i + 1)` holds: the first
/// column's, the one after it (whole wherever there is a whole one) and the last.
fn largest_overlap(low: f32, high: f32) -> f32 {
    let first = low.floor();
    let overlap = |at: f32| (high.min(at + 1.0) - low.max(at)).clamp(0.0, 1.0);
    overlap(first)
        .max(overlap(first + 1.0))
        .max(overlap((high - 1.0).ceil().max(first)))
}

/// A coverage as the level a mask holds: rounded to nearest, and lifted to one level where the
/// mark is owed the floor — [`owed_a_floor`].
fn stated(coverage: f32, floor: bool) -> u8 {
    if floor {
        level_of(pdf_render::expressible_coverage(coverage))
    } else {
        level_of(coverage)
    }
}

/// The same rectangle as `pdf_render::edge` states one, which is what the closed form takes.
fn area_of(rect: tiny_skia::Rect) -> pdf_render::Rect {
    pdf_render::Rect::from_corners(
        pdf_render::Point::new(rect.left(), rect.top()),
        pdf_render::Point::new(rect.right(), rect.bottom()),
    )
}

/// Writes an axis-aligned rectangle's own coverage into `mask` — ISO 32000-2 §10.7.4.
///
/// The same nine pieces [`fill_rectangles`] hands to `tiny-skia`'s rectangle scan converter — one
/// interior run, four edges, four corners — written out here because a `Mask` has no rectangle
/// entry point of its own, only `fill_path`. `pdf_render::rectangle_coverage` is the arithmetic in
/// both places, so the mark and the region are measured by one rule.
///
/// A positive coverage under one level of 255 is stated *at* one level only where `floor` says
/// the whole shape would otherwise disappear — [`owed_a_floor`], ADR 0419's reading of "no shape
/// ever disappears" taken per shape (ADR 1374). Everywhere else a coverage is rounded to nearest,
/// which is the closed form's own level.
///
/// **It takes the larger of what is there and what it writes**, which keeps
/// [`tiny_skia::Mask::fill_path`]'s "draws on top of existing data" contract in the only direction
/// that matters. Every caller in this crate fills a region that is clear — a fresh mask, a cleared
/// scratch, or the rows [`intersected`] has just zeroed — so the two are the same value there.
///
/// **The interior is a run rather than a loop of pixels**, and that is the measurement rather than
/// a preference: a page-wide rectangular clip is the commonest clip in the corpus, and asking
/// `pdf_render::rectangle_coverage` per pixel over one costs `colors.pdf`'s page **+33% of its
/// whole rasterisation**, where filling the run costs nothing measurable. The three calls a row
/// makes are its two boundary columns and one interior column, whose answer is the row's own
/// overlap because an interior column's is 1.
fn mask_rectangle(mask: &mut tiny_skia::Mask, rect: tiny_skia::Rect, floor: bool) {
    let (width, height) = (mask.width(), mask.height());
    let stride = width as usize;
    let (left, right) = (
        clamped(rect.left(), width),
        clamped(rect.right().ceil(), width),
    );
    let (top, bottom) = (
        clamped(rect.top(), height),
        clamped(rect.bottom().ceil(), height),
    );
    if left >= right || top >= bottom {
        return;
    }
    let area = area_of(rect);
    // The columns whose overlap is a whole pixel, which is where the run goes. Both boundary
    // columns are outside it, whether or not their own overlap happens to be whole.
    let inner =
        clamped(rect.left().ceil(), width) as usize..clamped(rect.right().floor(), width) as usize;
    let (left, right) = (left as usize, right as usize);
    let (top, bottom) = (top as usize, bottom as usize);
    for (row, scanline) in mask
        .data_mut()
        .chunks_exact_mut(stride)
        .enumerate()
        .skip(top)
        .take(bottom.saturating_sub(top))
    {
        let mut boundaries = [None, None];
        if inner.start > left {
            boundaries[0] = Some(left);
        }
        if inner.end < right {
            boundaries[1] = Some(right.saturating_sub(1));
        }
        for column in boundaries.into_iter().flatten() {
            let coverage = pdf_render::rectangle_coverage(area, f32_of(column), f32_of(row));
            if coverage > 0.0
                && let Some(byte) = scanline.get_mut(column)
            {
                *byte = (*byte).max(stated(coverage, floor));
            }
        }
        if inner.is_empty() {
            continue;
        }
        let down = pdf_render::rectangle_coverage(area, f32_of(inner.start), f32_of(row));
        if down <= 0.0 {
            continue;
        }
        let level = stated(down, floor);
        if let Some(run) = scanline.get_mut(inner.start..inner.end) {
            for byte in run {
                *byte = (*byte).max(level);
            }
        }
    }
}

/// A pixel index as the coordinate of its own lower corner, which is what §10.7.4's `i` and `j`
/// are. Exact for every raster this backend can allocate.
#[expect(
    clippy::cast_precision_loss,
    reason = "a raster's own pixel index, bounded by `MAX_EXTENT` and far inside f32's integers"
)]
fn f32_of(index: usize) -> f32 {
    index as f32
}

/// A coverage in `0.0..=1.0` as the level an eight-bit mask holds, rounded to nearest.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is a coverage clamped to 0..=1 multiplied by 255, so the cast is in range \
              by construction"
)]
fn level_of(coverage: f32) -> u8 {
    (coverage.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Adds §10.7.4's second fill into a mask the first is already in — ISO 32000-2 §10.7.4.
///
/// A clipping path whose subpaths do not all enclose an area states a region that is the *union*
/// of two fills under two different rules: the area-enclosing subpaths under the operator's own
/// rule, and the marks the clause leaves for the rest under the non-zero rule
/// ([`pdf_render::clip_region`]). This backend is where that union is composed rather than
/// approximated, because its mask is bytes it owns (ADR 1231).
///
/// # Why the two coverages are summed
///
/// A pixel the two fills both reach partly is covered by the area of their *union* there, and
/// neither `max` nor the source-over `a + b - ab` a second `fill_path` would perform is that
/// area. The sum, capped at the whole pixel, is the bound §10.7.4 states the direction of: "The
/// area covered by painted pixels shall always be at least as large as the area of the original
/// shape", and the clause's own answer for a region is larger still — "a filling region is
/// considered to intersect every pixel through which its boundary passes, even if the interior of
/// the filling region is empty", which admits such a pixel whole. So the sum is between this
/// backend's anti-aliased departure and the clause's own set, and it is exact wherever the two
/// fills do not overlap inside one pixel, which is everywhere the two shapes do not cross.
///
/// The second fill goes into `scratch` rather than on top of `mask`, so that the composition is
/// this function's and not whichever of three scan-conversion routes [`mask_fill`] took.
pub(crate) fn mask_union(
    mask: &mut tiny_skia::Mask,
    (scratch, cells): (&mut tiny_skia::Mask, &mut crate::area::Buffers),
    marks: &tiny_skia::Path,
    anti_alias: bool,
    place: Place,
) -> Result<(), CpuRasterError> {
    scratch.clear();
    mask_fill(
        scratch,
        cells,
        marks,
        tiny_skia::FillRule::Winding,
        anti_alias,
        (place, &Exact::Unknown),
    )?;
    for (kept, &added) in mask.data_mut().iter_mut().zip(scratch.data()) {
        *kept = (*kept).saturating_add(added);
    }
    Ok(())
}

/// Narrows `mask` by a further clip path, taking the **smaller** of the two coverages.
///
/// `scratch` must have `mask`'s dimensions; it is cleared here and holds the new clip's own
/// coverage while the two are composed.
///
/// # Why this is not [`tiny_skia::Mask::intersect_path`]
///
/// That method multiplies the two coverages, and ISO 32000-2 §10.7.4 states a clip as a set
/// rather than as a coverage:
///
/// > For clipping, the clipping region consists of the set of pixels that would be included by
/// > a fill operation. Subsequent painting operations shall affect a region that is the
/// > intersection of the set of pixels defined by the clipping region with the set of pixels
/// > for the region to be painted.
///
/// §8.5.4 says the same thing from the transparent imaging model's side — "\[t]he effective
/// shape is the intersection of the object's intrinsic shape with the clipping path; the source
/// shape value shall be 0.0 outside this intersection" — which constrains a clip's effect
/// *outside* the region and says nothing about lowering anything inside it.
///
/// A clipping region taken by the fill rule is 0 or 1 at every pixel, and on such a pair `min`
/// and a product are the same function, so neither composition is derived from the clause
/// directly. What decides between them is that this backend **anti-aliases**, which is
/// departure (1) of §10.7.4's ledger row: a boundary pixel carries a fraction, and two clip
/// boundaries falling in the same pixel then meet. There the two compositions part:
///
/// - a product raises that fraction to a power, so a rectangle stated as a clip *n* times over
///   is drawn with an edge at `cᶰ`, further from the clause's whole pixel with every restatement
///   and in the direction the same subclause's "\[t]he area covered by painted pixels shall
///   always be at least as large as the area of the original shape" forbids;
/// - `min` is exact where the two boundaries coincide or nest — restating a clip then changes
///   nothing, which is what a set intersection does — and elsewhere it is never below the
///   product, so it is never further from the clause than the product is.
///
/// Neither is the clause's own answer for two *unrelated* boundaries sharing a pixel: the
/// exact one there is the area of the intersection of the paths, which needs a conflation-free
/// rasteriser. `min` is the composition that never moves away from the clause, and the bound on
/// what it does not reach is [`doc/todo/11`](../../../doc/todo/11-shapes-that-still-disappear.md).
pub(crate) fn mask_intersect(
    mask: &mut tiny_skia::Mask,
    (scratch, cells): (&mut tiny_skia::Mask, &mut crate::area::Buffers),
    path: &tiny_skia::Path,
    fill_rule: tiny_skia::FillRule,
    anti_alias: bool,
    (place, exact): (Place, &Exact),
    union: Option<(&tiny_skia::Path, &mut tiny_skia::Mask)>,
) -> Result<(), CpuRasterError> {
    scratch.clear();
    mask_fill(scratch, cells, path, fill_rule, anti_alias, (place, exact))?;
    // §10.7.4's region for this step is the union of two fills, composed before it is
    // intersected with the chain above it: "Subsequent painting operations shall affect a region
    // that is the intersection of the set of pixels defined by the clipping region with the set
    // of pixels for the region to be painted", and the clipping region is the whole union.
    if let Some((marks, second)) = union {
        mask_union(scratch, (second, cells), marks, anti_alias, place)?;
    }
    for (kept, &added) in mask.data_mut().iter_mut().zip(scratch.data()) {
        *kept = (*kept).min(added);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        Exact, Reach, SUPERSAMPLED_LIMIT, banded, expressible, mask_rectangle, owed_a_floor,
        reached_pixels,
    };

    /// Every pixel `path` marks under `at`, as `tiny-skia`'s anti-aliased converter marks it, lies
    /// in one of `bands`, and no two bands share a row.
    fn bands_hold_every_marked_pixel(
        path: &tiny_skia::Path,
        at: tiny_skia::Transform,
        (width, height): (u32, u32),
        bands: &[Reach],
    ) {
        let mut mask = tiny_skia::Mask::new(width, height).expect("a mask");
        mask.fill_path(path, tiny_skia::FillRule::Winding, true, at);
        let rows = mask.data().chunks_exact(width as usize).zip(0_u32..);
        for (x, y) in rows.flat_map(|(row, y)| {
            row.iter()
                .zip(0_u32..)
                .filter(|&(&level, _)| level != 0)
                .map(move |(_, x)| (x, y))
        }) {
            assert!(
                bands.iter().any(|band| (band.left..band.right).contains(&x)
                    && (band.top..band.bottom).contains(&y)),
                "pixel ({x}, {y}) is marked outside every band"
            );
        }
        for pair in bands.windows(2) {
            if let [above, below] = pair {
                assert!(above.bottom <= below.top, "bands overlap");
            }
        }
    }

    /// A line one and a half pixels wide across a 2000-pixel square is drawn over bands whose area
    /// is a few per cent of its box (ADR 5229) — the box is what a coverage-buffer mark cost
    /// before — and the bands hold every pixel the library's own converter marks for it.
    #[test]
    fn a_thin_diagonal_is_drawn_over_bands_and_not_its_box() {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(10.0, 10.0);
        builder.line_to(11.5, 10.0);
        builder.line_to(1990.0, 1988.5);
        builder.line_to(1990.0, 1990.0);
        builder.line_to(1988.5, 1990.0);
        builder.line_to(10.0, 11.5);
        builder.close();
        let path = builder.finish().expect("a thin diagonal");
        let at = tiny_skia::Transform::identity();
        let reach = reached_pixels(&path, at, 2000, 2000).expect("on the surface");
        let bands = banded(&path, at, reach).expect("taller than a band");
        let area = |band: &Reach| {
            u64::from(band.right.saturating_sub(band.left))
                .saturating_mul(u64::from(band.bottom.saturating_sub(band.top)))
        };
        let drawn: u64 = bands.iter().map(area).sum();
        assert!(
            drawn.saturating_mul(25) <= area(&reach),
            "{drawn} pixels drawn of a box of {}",
            area(&reach)
        );
        bands_hold_every_marked_pixel(&path, at, (2000, 2000), &bands);
    }

    /// A curve's bands come from its control points' hull, so they hold the curve wherever it
    /// bulges past the line between its ends: a quarter circle stroked as an outline, under a
    /// rotation and a scale, and a quadratic arch.
    #[test]
    fn a_curves_bands_hold_every_pixel_it_marks() {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(400.0, 20.0);
        builder.cubic_to(400.0, 230.0, 230.0, 400.0, 20.0, 400.0);
        builder.line_to(20.0, 397.0);
        builder.cubic_to(228.0, 397.0, 397.0, 228.0, 397.0, 20.0);
        builder.close();
        builder.move_to(40.0, 380.0);
        builder.quad_to(200.0, -100.0, 360.0, 380.0);
        builder.line_to(358.0, 380.0);
        builder.quad_to(200.0, -96.0, 42.0, 380.0);
        builder.close();
        let path = builder.finish().expect("two curved outlines");
        let at = tiny_skia::Transform::from_row(0.9, 0.3, -0.3, 0.9, 150.0, 10.0);
        let reach = reached_pixels(&path, at, 600, 600).expect("on the surface");
        let bands = banded(&path, at, reach).expect("taller than a band");
        bands_hold_every_marked_pixel(&path, at, (600, 600), &bands);
    }

    /// §10.7.4's floor is asked of the shape (ADR 1374): a rectangle no pixel of which reaches a
    /// level is lifted to one where it lies, and a rectangle that shows elsewhere keeps its
    /// boundary sliver at the sliver's own level, which is none.
    #[test]
    fn a_rectangle_is_lifted_only_where_the_whole_of_it_would_disappear() {
        let rect = |l, t, r, b| tiny_skia::Rect::from_ltrb(l, t, r, b).expect("a rectangle");
        let speck = rect(1.3, 1.3, 1.301, 1.301);
        let sliver_of_a_square = rect(0.9999, 0.0, 3.0, 3.0);
        assert!(owed_a_floor([speck].into_iter()));
        assert!(!owed_a_floor([sliver_of_a_square].into_iter()));
        assert!(!owed_a_floor([speck, sliver_of_a_square].into_iter()));

        let mut mask = tiny_skia::Mask::new(4, 4).expect("a mask");
        mask_rectangle(&mut mask, speck, true);
        assert_eq!(mask.data()[4 + 1], 1, "the speck is not lost");
        let mut mask = tiny_skia::Mask::new(4, 4).expect("a mask");
        mask_rectangle(&mut mask, sliver_of_a_square, false);
        assert_eq!(
            mask.data()[4],
            0,
            "column 0 holds a ten-thousandth of the square"
        );
        assert_eq!(mask.data()[4 + 1], 255);
    }

    /// A half-plane whose vertical edge falls at `x`, covering the rest of a 4-row mask.
    fn half_plane(x: f32) -> tiny_skia::Path {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(x, -1.0);
        builder.line_to(8.0, -1.0);
        builder.line_to(8.0, 5.0);
        builder.line_to(x, 5.0);
        builder.close();
        builder.finish().expect("a rectangle")
    }

    /// Builds the mask for a chain of half-planes, root first, the way `MaskCache::build` does.
    fn chain(edges: &[f32]) -> Vec<u8> {
        let (root, nested) = edges.split_first().expect("a root");
        let mut mask = tiny_skia::Mask::new(8, 4).expect("a mask");
        let mut scratch = tiny_skia::Mask::new(8, 4).expect("a scratch mask");
        super::mask_fill(
            &mut mask,
            &mut crate::area::Buffers::default(),
            &half_plane(*root),
            tiny_skia::FillRule::Winding,
            true,
            (
                super::Place::surface(tiny_skia::Transform::identity()),
                &Exact::Unknown,
            ),
        )
        .expect("a test path is within the bound on a path's edges");
        for edge in nested {
            super::mask_intersect(
                &mut mask,
                (&mut scratch, &mut crate::area::Buffers::default()),
                &half_plane(*edge),
                tiny_skia::FillRule::Winding,
                true,
                (
                    super::Place::surface(tiny_skia::Transform::identity()),
                    &Exact::Unknown,
                ),
                None,
            )
            .expect("a test path is within the bound on a path's edges");
        }
        mask.data().to_vec()
    }

    /// A rectangle of `mask_fill`'s own vocabulary, given as both the path and the closed form.
    fn covering_rectangle(ltrb: (f32, f32, f32, f32)) -> (tiny_skia::Path, Exact) {
        let rect = tiny_skia::Rect::from_ltrb(ltrb.0, ltrb.1, ltrb.2, ltrb.3).expect("a rectangle");
        let mut builder = tiny_skia::PathBuilder::new();
        builder.push_rect(rect);
        (builder.finish().expect("a rectangle"), Exact::One(rect))
    }

    /// The mask `mask_fill` writes for `shape` over an 8 × 4 mask.
    fn mask_of(shape: &(tiny_skia::Path, Exact)) -> Vec<u8> {
        let mut mask = tiny_skia::Mask::new(8, 4).expect("a mask");
        super::mask_fill(
            &mut mask,
            &mut crate::area::Buffers::default(),
            &shape.0,
            tiny_skia::FillRule::Winding,
            true,
            (
                super::Place::surface(tiny_skia::Transform::identity()),
                &shape.1,
            ),
        )
        .expect("a test path is within the bound on a path's edges");
        mask.data().to_vec()
    }

    /// The claim [`super::admits_every_pixel`] rests on, and the reason it is pinned here rather
    /// than left to a page: a rectangle containing the mask on all four sides is scan-converted to
    /// the *last* level at every pixel, so `min(kept, 255)` is `kept` and a chain step stating one
    /// may be declined instead of composed. Nothing a document draws could tell the two apart —
    /// what would break the optimisation is `mask_rectangle` writing 254 somewhere, and this is the
    /// only instrument that sees it. ADR 0656.
    #[test]
    fn a_rectangle_containing_the_mask_is_filled_to_the_last_level() {
        let covering = covering_rectangle((-3.0, -3.0, 11.0, 7.0));
        assert!(super::admits_every_pixel(&covering.1, (8, 4)));
        assert!(
            mask_of(&covering).iter().all(|&level| level == u8::MAX),
            "a covering rectangle left a pixel below the last level: {:?}",
            mask_of(&covering)
        );
    }

    /// The same claim for the rectangles this predicate mostly finds, which are the ones
    /// [`super::mask_rectangle`]'s closed form declines: past [`super::SUPERSAMPLED_LIMIT`]
    /// `mask_fill` hands the path to the library with anti-aliasing off, and the level it writes
    /// there is the whole of what makes declining the step a saving rather than a change. Both
    /// settings of `anti_alias` are asked, because the caller's is a rasteriser-wide flag and this
    /// predicate no longer reads it. ADR 0656.
    #[test]
    fn a_rectangle_beyond_the_expressible_range_still_fills_every_pixel() {
        let huge = covering_rectangle((-40_000.0, -40_000.0, 40_000.0, 40_000.0));
        assert!(
            !huge.1.usable(),
            "the rectangle has to be outside the expressible range for this to be the case it is              about"
        );
        assert!(super::admits_every_pixel(&huge.1, (8, 4)));
        for anti_alias in [true, false] {
            let mut mask = tiny_skia::Mask::new(8, 4).expect("a mask");
            super::mask_fill(
                &mut mask,
                &mut crate::area::Buffers::default(),
                &huge.0,
                tiny_skia::FillRule::Winding,
                anti_alias,
                (
                    super::Place::surface(tiny_skia::Transform::identity()),
                    &huge.1,
                ),
            )
            .expect("a test path is within the bound on a path's edges");
            assert!(
                mask.data().iter().all(|&level| level == u8::MAX),
                "with anti_alias={anti_alias} a rectangle containing the mask left a pixel below                  the last level: {:?}",
                mask.data()
            );
        }
    }

    /// The other side of it: the predicate says no wherever the fill would leave a pixel short,
    /// including by a fraction of one — a mask a hair narrower than the region is exactly the case
    /// dropping the step would get wrong, and `TargetSpec::for_page` rounds a page's extent up, so
    /// it is the common case rather than a contrived one.
    #[test]
    fn a_rectangle_short_of_the_mask_admits_less_than_every_pixel() {
        for short in [
            (-3.0, -3.0, 7.75, 7.0),
            (-3.0, -3.0, 11.0, 3.5),
            (0.25, -3.0, 11.0, 7.0),
            (-3.0, 0.25, 11.0, 7.0),
        ] {
            let shape = covering_rectangle(short);
            assert!(
                !super::admits_every_pixel(&shape.1, (8, 4)),
                "{short:?} was called covering"
            );
            assert!(
                mask_of(&shape).iter().any(|&level| level < u8::MAX),
                "{short:?} filled every pixel to the last level after all"
            );
        }
    }

    /// §10.7.4's clipping paragraph: a clip is a set of pixels, and a set intersected with
    /// itself is that set. The edge is fractional, which is the only placement where a product
    /// and a minimum differ at all.
    #[test]
    fn restating_a_clip_leaves_the_mask_alone() {
        let once = chain(&[2.25]);
        assert!(
            once.iter().any(|&value| value > 0 && value < 255),
            "the edge must be partly covered for this to discriminate: {once:?}"
        );
        for rungs in 2..=6 {
            assert_eq!(
                chain(&vec![2.25; rungs]),
                once,
                "{rungs} coincident clips must give one clip's mask"
            );
        }
    }

    /// Two boundaries that merely share a pixel take the smaller coverage rather than their
    /// product — never below the product, so never further from the clause's whole pixel.
    #[test]
    fn two_boundaries_in_one_pixel_take_the_smaller_coverage() {
        let wide = chain(&[2.25]);
        let narrow = chain(&[2.75]);
        let both = chain(&[2.25, 2.75]);
        for (index, &value) in both.iter().enumerate() {
            assert_eq!(
                value,
                wide[index].min(narrow[index]),
                "cell {index} of the composed chain"
            );
        }
        let edge = 2_usize;
        assert!(
            both[edge] > 0,
            "the shared column must survive the composition: {both:?}"
        );
    }

    /// The mask two portions of one path state, through [`Exact::Shared`]'s construction.
    fn shared(portions: [(f32, f32, f32, f32); 2]) -> Vec<u8> {
        let mut builder = tiny_skia::PathBuilder::new();
        let mut exact = Vec::new();
        for (left, top, right, bottom) in portions {
            let rect = tiny_skia::Rect::from_ltrb(left, top, right, bottom)
                .expect("a rectangle with area");
            builder.push_rect(rect);
            exact.push(rect);
        }
        let path = builder.finish().expect("two rectangles");
        let mut mask = tiny_skia::Mask::new(8, 4).expect("a mask");
        super::mask_fill(
            &mut mask,
            &mut crate::area::Buffers::default(),
            &path,
            tiny_skia::FillRule::Winding,
            true,
            (
                super::Place::surface(tiny_skia::Transform::identity()),
                &Exact::Shared(std::mem::take(&mut exact)),
            ),
        )
        .expect("a test path is within the bound on a path's edges");
        mask.data().to_vec()
    }

    /// A pixel two portions of one object reach is covered by their **sum** — ISO 32000-2 §11.6.2.
    ///
    /// The two are portions of one object, so what covers the pixel is the area of their union;
    /// `pdf_render::edge` makes their interiors disjoint, so that area adds. Compositing them one
    /// at a time would apply §11.3.7.3's union function instead — the clause the same sentence
    /// forbids reaching for here — and taking the larger of the two would simply lose one.
    ///
    /// **The expected value discriminates all three constructions and the rounding as well.** Each
    /// portion covers device row 0 by 0.3 and the object covers it by 0.6: `0.6 × 255` is 153,
    /// where the two portions' own rounded levels sum to `77 + 77 = 154`, the larger of them is 77,
    /// and §11.3.7.3's union of the two would be `1 − 0.7 · 0.7 = 0.51`, or 130.
    #[test]
    fn two_portions_in_one_pixel_are_summed_and_rounded_once() {
        let mask = shared([(1.0, 0.0, 5.0, 0.3), (1.0, 0.3, 5.0, 0.6)]);
        assert_eq!(
            mask.get(2).copied(),
            Some(153),
            "device row 0 of an object covering it 0.6: {mask:?}"
        );
    }

    /// A pixel only one portion reaches keeps that portion's own area, which is the first pass on
    /// its own — ISO 32000-2 §10.7.4.
    ///
    /// The two portions share device column 3, where the seam at x = 3.4 falls, and no other: the
    /// left one covers column 1 whole and 0.4 of column 3, the right one 0.6 of column 3 and column
    /// 5 whole. So the shared column is the object's own whole pixel and the two ends are ordinary
    /// edges, in one raster.
    #[test]
    fn a_pixel_one_portion_reaches_keeps_that_portions_area() {
        let mask = shared([(1.0, 0.0, 3.4, 1.0), (3.4, 0.0, 6.25, 1.0)]);
        assert_eq!(
            mask.get(1).copied(),
            Some(255),
            "the left portion's interior"
        );
        assert_eq!(mask.get(3).copied(), Some(255), "the seam, covered whole");
        assert_eq!(
            mask.get(6).copied(),
            Some(64),
            "the right portion's own edge, 0.25 of its pixel: {mask:?}"
        );
    }

    /// The alpha of the first row of a pixmap two portions of one path were filled onto.
    fn shared_fill(portions: [(f32, f32, f32, f32); 2], clip: super::Clip<'_>) -> Vec<u8> {
        let mut builder = tiny_skia::PathBuilder::new();
        let mut exact = Vec::new();
        for (left, top, right, bottom) in portions {
            let rect = tiny_skia::Rect::from_ltrb(left, top, right, bottom)
                .expect("a rectangle with area");
            builder.push_rect(rect);
            exact.push(rect);
        }
        let path = builder.finish().expect("two rectangles");
        let mut pixmap = tiny_skia::Pixmap::new(8, 4).expect("a pixmap");
        let paint = tiny_skia::Paint {
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        super::fill_rectangles(
            &mut pixmap.as_mut(),
            (&path, &Exact::Shared(exact)),
            &paint,
            super::Place::surface(tiny_skia::Transform::identity()),
            clip,
        )
        .expect("a test path is within the bound on a path's edges");
        pixmap
            .pixels()
            .iter()
            .take(8)
            .map(|pixel| pixel.alpha())
            .collect()
    }

    /// A mark whose portions share a pixel still meets whatever masks it — ISO 32000-2 §11.3.7.2.
    ///
    /// `tiny-skia` takes one mask per draw and the composed coverage **is** that mask here, so a
    /// soft mask standing beside no clipping region at all has to be multiplied in by this
    /// construction or it is simply dropped. Table 136's `fₘ` is a value that multiplies rather
    /// than a set that intersects, so the row carries the product: 0.6 of a pixel under a mask of
    /// 128 is `round(153 · 128 / 255)` = 77, where losing the mask would leave the bare 153.
    #[test]
    fn a_shared_mark_composes_its_coverage_with_whatever_masks_it() {
        let portions = [(1.0, 0.0, 5.0, 0.3), (1.0, 0.3, 5.0, 0.6)];
        let scratch = super::Scratch::default();
        let bare = shared_fill(portions, super::Clip::Unclipped { scratch: &scratch });
        assert_eq!(
            bare.get(2).copied(),
            Some(153),
            "the object's own coverage, unmasked: {bare:?}"
        );
        let soft = flat(128);
        let masked = shared_fill(
            portions,
            super::Clip::Value {
                value: &soft,
                scratch: &scratch,
            },
        );
        assert_eq!(
            masked.get(2).copied(),
            Some(77),
            "the same coverage under a soft mask of 128: {masked:?}"
        );
    }

    /// The mask a half-plane at `x` states, page-sized, the way a clip chain's root is built.
    fn region(x: f32) -> tiny_skia::Mask {
        let mut mask = tiny_skia::Mask::new(8, 4).expect("a mask");
        super::mask_fill(
            &mut mask,
            &mut crate::area::Buffers::default(),
            &half_plane(x),
            tiny_skia::FillRule::Winding,
            true,
            (
                super::Place::surface(tiny_skia::Transform::identity()),
                &Exact::Unknown,
            ),
        )
        .expect("a test path is within the bound on a path's edges");
        mask
    }

    /// Fills the half-plane at `mark` through `clip`, and returns the alpha of every pixel of
    /// the first row.
    ///
    /// Black onto transparency, so the alpha channel *is* the coverage the composition arrived
    /// at and nothing has to be undone to read it.
    fn painted(
        mark: f32,
        clip: impl for<'a> FnOnce(&'a tiny_skia::Mask, &'a super::Scratch) -> super::Clip<'a>,
    ) -> Vec<u8> {
        let mut pixmap = tiny_skia::Pixmap::new(8, 4).expect("a pixmap");
        let region = region(2.25);
        let scratch = super::Scratch::default();
        let paint = tiny_skia::Paint {
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        super::fill(
            &mut pixmap.as_mut(),
            &half_plane(mark),
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            clip(&region, &scratch),
        )
        .expect("a test path is within the bound on a path's edges");
        pixmap
            .pixels()
            .iter()
            .take(8)
            .map(|pixel| pixel.alpha())
            .collect()
    }

    /// §8.5.4's closed form: "[t]he effective shape is the intersection of the object's
    /// intrinsic shape with the clipping path", and a set intersected with a set that contains
    /// it is itself. So a mark whose own boundary coincides with its clip's must be painted at
    /// the coverage it would have been painted at unclipped — at *every* pixel, the boundary's
    /// included.
    ///
    /// The placement is fractional deliberately: on an integer boundary every coverage is 0 or
    /// 255, where `min` and a product are the same function and this would pass against either.
    #[test]
    fn a_clip_that_contains_the_mark_leaves_its_coverage_alone() {
        let unclipped = painted(2.25, |_, scratch| super::Clip::Unclipped { scratch });
        let boundary = 2;
        assert!(
            (1..255).contains(&unclipped[boundary]),
            "the boundary column must be partly covered for this to discriminate: {unclipped:?}"
        );
        assert_eq!(
            painted(2.25, |mask, scratch| super::Clip::Region { mask, scratch }),
            unclipped,
            "a clip coincident with the mark's own edge must not lower its coverage"
        );
    }

    /// The same scene composed as a product, which is what the clause's *other* mechanism does
    /// and what this backend did everywhere before: §11.6.5's soft mask is a value and Table 142
    /// multiplies it into the object's alpha. Two coverages of `c` give `c²`, so the two
    /// compositions must part on this geometry — which is what makes the assertion above a test
    /// of the composition rather than of the scan converter.
    #[test]
    fn a_value_multiplies_where_a_region_intersects() {
        let region = painted(2.25, |mask, scratch| super::Clip::Region { mask, scratch });
        let value = painted(2.25, |mask, scratch| super::Clip::Value {
            value: mask,
            scratch,
        });
        let boundary = 2;
        assert!(
            u32::from(region[boundary]) > u32::from(value[boundary]) + 32,
            "a region must admit far more of the boundary than a product does: \
             {region:?} against {value:?}"
        );
    }

    /// The mask a soft mask of constant value states, over the whole 8×4 raster.
    ///
    /// Constant because §11.6.5.1 gives a soft mask a value everywhere, and a mask over an
    /// empty group is that constant — the one soft mask whose every pixel can be written down.
    fn flat(value: u8) -> tiny_skia::Mask {
        let mut mask = tiny_skia::Mask::new(8, 4).expect("a mask");
        mask.data_mut().fill(value);
        mask
    }

    /// A clip at `x` folded into a soft mask of constant `value`, the way `MaskCache::combine`
    /// folds them: the product for every draw, and the soft mask's own rows beside it.
    fn folded(x: f32, value: u8) -> (tiny_skia::Mask, Vec<u8>) {
        let mut product = region(x);
        for pixel in product.data_mut() {
            *pixel = super::scaled(*pixel, value);
        }
        let values = vec![value; 8 * 4];
        (product, values)
    }

    /// Fills the half-plane at `mark` through `clip`, and returns the first row's alphas.
    ///
    /// Black onto transparency, so the alpha channel *is* the coverage the composition
    /// arrived at, exactly as in [`painted`].
    fn filled(mark: f32, clip: super::Clip<'_>) -> Vec<u8> {
        let mut pixmap = tiny_skia::Pixmap::new(8, 4).expect("a pixmap");
        let paint = tiny_skia::Paint {
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        super::fill(
            &mut pixmap.as_mut(),
            &half_plane(mark),
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            clip,
        )
        .expect("a test path is within the bound on a path's edges");
        pixmap
            .pixels()
            .iter()
            .take(8)
            .map(|pixel| pixel.alpha())
            .collect()
    }

    /// The same identity with §11.6.5's value standing beside §10.7.4's set.
    ///
    /// §8.5.4 intersects the clipping path with the object's *intrinsic* shape, and
    /// §11.3.7.2 multiplies the mask shape into what comes out — so `min(M, C) · S`, and with
    /// `M ⊆ C` that is `M · S`, which is the mark under the soft mask and no clip at all. The
    /// clip must therefore take nothing, exactly as it takes nothing when it is alone.
    ///
    /// The boundary column of this scene, a half-plane at device 2.25 under a coincident clip
    /// and a soft mask of 128 of 255:
    ///
    /// ```text
    ///   the mark's own coverage, unmasked and unclipped   192
    ///   the mark under the soft mask alone                 96   = round(192 × 128 / 255)
    ///   the product taken as a value, which was drawn      72   = round(192 ×  96 / 255)
    ///   min(M · S, C · S), which is drawn now              96
    /// ```
    #[test]
    fn a_clip_folded_into_a_soft_mask_still_takes_nothing_from_the_mark() {
        let soft = 128;
        let unclipped = filled(
            2.25,
            super::Clip::Value {
                value: &flat(soft),
                scratch: &super::Scratch::default(),
            },
        );
        let boundary = 2;
        assert!(
            (1..255).contains(&unclipped[boundary]),
            "the boundary column must be partly covered for this to discriminate: {unclipped:?}"
        );
        let (product, values) = folded(2.25, soft);
        let scratch = super::Scratch::default();
        let clipped = filled(
            2.25,
            super::Clip::Both {
                product: &product,
                value: &values,
                scratch: &scratch,
            },
        );
        for (index, (&got, &want)) in clipped.iter().zip(unclipped.iter()).enumerate() {
            assert!(
                got.abs_diff(want) <= 1,
                "cell {index}: a coincident clip moved the soft-masked mark, \
                 {clipped:?} against {unclipped:?}"
            );
        }
    }

    /// The same scene with the product taken as a plain value — the composition this replaces
    /// — which must part from it by far more than the level the assertion above allows.
    ///
    /// Without this the test above would pass against a construction that never looked at the
    /// clip, since the two agree everywhere except in the boundary column.
    #[test]
    fn folding_the_clip_into_the_value_would_square_the_boundary() {
        let soft = 128;
        let (product, values) = folded(2.25, soft);
        let squared = filled(
            2.25,
            super::Clip::Value {
                value: &product,
                scratch: &super::Scratch::default(),
            },
        );
        let scratch = super::Scratch::default();
        let composed = filled(
            2.25,
            super::Clip::Both {
                product: &product,
                value: &values,
                scratch: &scratch,
            },
        );
        let boundary = 2;
        assert!(
            u32::from(composed[boundary]) > u32::from(squared[boundary]) + 16,
            "the intersection must admit far more of the boundary than the product does: \
             {composed:?} against {squared:?}"
        );
    }

    /// The same identity where the clip **contains** the mark instead of coinciding with it,
    /// which is the axis every coincident scene leaves at its default.
    ///
    /// **A coincident clip cannot see whether the mark was scaled by the value at all**, and
    /// that is arithmetic rather than luck: where `C = M` the wrong composition `min(M, C·S)`
    /// is `min(M, M·S)`, which is `M·S` because `S ≤ 1` — the right answer, by coincidence of
    /// the scene rather than of the code. Every other scene here puts the clip's edge on the
    /// mark's, so all of them pass against a composition that never multiplies the value in.
    /// This one offsets the two by half a pixel inside one column, where the mark's coverage
    /// falls *below* the product and the two part.
    ///
    /// The mark at device 2.75 under a clip at 2.25 and a soft mask of 128 of 255, column 2:
    ///
    /// ```text
    ///   the mark's own coverage                             64 of 255
    ///   the clip's                                         192
    ///   the product `C · S`, which bounds the composition   96
    ///   min(M · S, C · S) = M · S, which is drawn           32   — the mark lies inside the clip
    ///   min(M, C · S) — the value never applied to the mark 64
    /// ```
    #[test]
    fn a_clip_that_contains_the_mark_takes_nothing_from_it_under_a_soft_mask() {
        let soft = 128;
        let alone = filled(
            2.75,
            super::Clip::Value {
                value: &flat(soft),
                scratch: &super::Scratch::default(),
            },
        );
        let boundary = 2;
        assert!(
            (1..255).contains(&alone[boundary]),
            "the boundary column must be partly covered for this to discriminate: {alone:?}"
        );
        let (product, values) = folded(2.25, soft);
        assert!(
            product.data()[boundary] != 0 && product.data()[boundary] != soft,
            "the clip must be fractional under the mark, or the composition declines"
        );
        let scratch = super::Scratch::default();
        let contained = filled(
            2.75,
            super::Clip::Both {
                product: &product,
                value: &values,
                scratch: &scratch,
            },
        );
        for (index, (&got, &want)) in contained.iter().zip(alone.iter()).enumerate() {
            assert!(
                got.abs_diff(want) <= 1,
                "cell {index}: a clip containing the mark moved the soft-masked mark, \
                 {contained:?} against {alone:?}"
            );
        }
    }

    /// A clip whose values are all 0 or 255 under the mark is a set already, and there the
    /// product *is* the intersection — so the substitution declines and the ordinary draw
    /// stands, byte for byte.
    #[test]
    fn a_clip_on_the_pixel_grid_is_drawn_the_ordinary_way() {
        let mut pixmap = tiny_skia::Pixmap::new(8, 4).expect("a pixmap");
        let region = region(3.0);
        assert!(
            region.data().iter().all(|&v| v == 0 || v == u8::MAX),
            "a clip on the grid must be a set for this to be the case it is about"
        );
        let paint = tiny_skia::Paint {
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        let mark = half_plane(2.25);
        super::fill(
            &mut pixmap.as_mut(),
            &mark,
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            super::Clip::Region {
                mask: &region,
                scratch: &super::Scratch::default(),
            },
        )
        .expect("a test path is within the bound on a path's edges");
        let mut ordinary = tiny_skia::Pixmap::new(8, 4).expect("a pixmap");
        ordinary.as_mut().fill_path(
            &mark,
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            Some(&region),
        );
        assert_eq!(pixmap.data(), ordinary.data());
    }

    /// A triangle running from the page out to `reach`, which is what a damaged content
    /// stream states and what ADR 0269's two witnesses state.
    fn spike(reach: f32) -> tiny_skia::Path {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(10.0, 10.0);
        builder.line_to(reach, reach * 200.0);
        builder.line_to(20.0, 10.0);
        builder.close();
        builder
            .finish()
            .expect("three lines and a close form a path")
    }

    #[test]
    fn a_path_inside_the_range_keeps_its_anti_aliasing() {
        assert!(expressible(
            &spike(4.0),
            tiny_skia::Transform::identity(),
            0.0
        ));
    }

    #[test]
    fn a_path_outside_the_range_loses_it() {
        assert!(!expressible(
            &spike(SUPERSAMPLED_LIMIT + 1.0),
            tiny_skia::Transform::identity(),
            0.0
        ));
    }

    /// The bound is on the *device* coordinates, so a transform that brings the geometry back
    /// inside the range is a path that keeps its anti-aliasing.
    #[test]
    fn the_transform_is_what_the_range_is_read_after() {
        let path = spike(1.0e6);
        let at = tiny_skia::Transform::identity();
        assert!(!expressible(&path, at, 0.0));
        assert!(expressible(
            &path,
            tiny_skia::Transform::from_scale(1.0e-6, 1.0e-8),
            0.0
        ));
    }

    /// tiny-skia 0.12.0 aborts the process on this geometry with anti-aliasing on, and
    /// returns without it. Both halves are asserted, because the second is what makes the
    /// substitution a remedy rather than a silence.
    #[test]
    fn the_witness_geometry_is_drawn_without_anti_aliasing() {
        let mut pixmap = tiny_skia::Pixmap::new(368, 542).expect("a page-sized pixmap");
        let path = spike(1.0e7);
        let at = tiny_skia::Transform::from_translate(163.0, 319.0).pre_scale(1.0, -1.0);
        assert!(!expressible(&path, at, 0.0));
        let paint = tiny_skia::Paint {
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        super::fill(
            &mut pixmap.as_mut(),
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            at,
            super::Clip::Unclipped {
                scratch: &super::Scratch::default(),
            },
        )
        .expect("a test path is within the bound on a path's edges");
        assert!(
            pixmap.data().iter().any(|&byte| byte != 0),
            "the visible part of the spike is still drawn"
        );
    }
}
