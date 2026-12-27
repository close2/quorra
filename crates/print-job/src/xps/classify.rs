//! Which of RFC 0017 §3.5's rows a display-list construct is, and so whether the writer states it
//! in XPS markup or hands it to a fallback region.
//!
//! The table has three kinds: *exact*, *constructed* and *fallback*. This crate writes the exact
//! rows: fills under both rules, clips, strokes with their width, caps, joins and dashes, solid
//! colour, decoded images, constant alpha, `Normal` groups isolated or not and alpha soft masks
//! without a transfer function (ADRs 4423, 4425, 4426, 4895), and three constructed ones: the
//! thinnest line as a pen one job pixel thick (ADR 4893) and mitres the limit keeps at some joins
//! and bevels at others as the stroke's outline, filled (ADR 4894). Every other
//! row — a constructed one not yet built included — is named here as a [`Construct`] and drawn as
//! the oracle's region (ADR 4427), so a construct the writer cannot state is never written as
//! something else.

use std::borrow::Cow;
use std::collections::BTreeMap;

use pdf_render::{
    BlendMode, ClipId, Color, Command, DisplayList, Image, ImageSource, LineJoin, Paint, Rect,
    SampleLayout, ShadingKind, SoftMask, SoftMaskKind, Stroke, TargetSpec,
};

use super::markup;

/// ECMA-388 section 18.2's Table 18–1: "Nested \<Canvas> elements", 16.
pub const DEEPEST_CANVAS: usize = 16;

/// A construct the writer does not state in markup, by the name of its row in RFC 0017 §3.5.
///
/// Each is the reason a fallback region exists, so it is what the job's report says beside the
/// region (ADR 4427 point 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Construct {
    /// No construct at all: the reader asked for every page as the oracle's raster (RFC 0017
    /// section 4.2's `--raster`, ADR 4975).
    Asked,
    /// A shading no gradient brush states (§8.7.4.5): a function-based one (ADR 4701), a radial
    /// one whose circles form a cone or keep one radius, a mesh whose colours no linear brushes
    /// follow within a quarter of a level under the mesh's bound (ADR 4702), one with
    /// `/Background` or `/AntiAlias`, one whose alpha varies, or any shading as a stroke's paint
    /// (ADRs 4424, 4509).
    Shading,
    /// An axial or radial shading whose ramp no 100 stops follow within a quarter of a level
    /// (ECMA-388 section 18.2; ADR 4509).
    GradientStops,
    /// A blend mode other than `Normal` (§11.3.5): ECMA-388 section 18.5 composes by the
    /// painter's model alone.
    BlendMode,
    /// The list's overprint mode (§11.7.4), which reads the backdrop.
    Overprint,
    /// A knockout group (§11.4.6).
    Knockout,
    /// A clipped group whose alpha is shape (§11.6.4.3's alpha source flag) with an element painted
    /// outside its clip: the oracle takes the clip into the group as shape, ECMA-388 has no way to
    /// say so (ADR 4450), and the group's clip is the only one bounding that element (ADR 4469).
    AlphaIsShapeClipped,
    /// A group or page with its own blending colour space (§11.3.4, §11.6.6).
    BlendingSpace,
    /// The thinnest line (§8.4.3.2) where no pen states it: under a transform with no stretch to
    /// measure a pixel by, or dashed under one that stretches some direction more than another,
    /// where the oracle dashes in the path's space and strokes in the device's (ADR 4893).
    ThinnestLine,
    /// Mitre joins some of which §8.4.3.5's limit bevels and some it keeps, on a path whose
    /// outline the writer does not fill in the stroke's place: one with a curve, a dash, a
    /// segment of no length or a width the oracle draws as §10.7.4's marks (ADR 4894).
    MitreLimit,
    /// Automatic stroke adjustment (§10.7.5), which ECMA-388 states nothing like.
    StrokeAdjustment,
    /// A dash array §8.4.3.6 draws no dash of: negative, or summing to zero.
    DegenerateDashes,
    /// An image whose samples are produced at the device's resolution (§11.6.5.2).
    DeviceGridImage,
    /// Coordinates past ECMA-388 section 18.2's ±10¹², not finite, a geometry past its 100 000
    /// points, or a dash, a gap or a phase past ±10¹² once stated in multiples of the stroke's
    /// thickness (ADR 4805).
    PastTheLimits,
    /// Canvases nested past ECMA-388 section 18.2's 16.
    NestedTooDeep,
    /// A page whose transfer functions (§10.5) the oracle applies after compositing.
    TransferFunction,
    /// A page separated into spot plates or converted for a press (§8.6.6.4, §14.11.5).
    Separation,
    /// A list construct this writer does not know.
    Unknown,
}

impl Construct {
    /// The row's name and clause, as the report states it.
    #[must_use]
    pub fn row(self) -> &'static str {
        match self {
            Self::Asked => "the whole page as a raster, as the reader asked (--raster)",
            Self::Shading => "shading (ISO 32000-2 §8.7.4.5)",
            Self::GradientStops => "gradient past ECMA-388 section 18.2's 100 stops (§8.7.4.5)",
            Self::BlendMode => "blend mode other than Normal (§11.3.5)",
            Self::Overprint => "overprint (§11.7.4)",
            Self::Knockout => "knockout group (§11.4.6)",
            Self::AlphaIsShapeClipped => "clipped group whose alpha is shape (§11.6.4.3)",
            Self::BlendingSpace => "blending colour space (§11.3.4)",
            Self::ThinnestLine => "zero-width line (§8.4.3.2)",
            Self::MitreLimit => "miter limit (§8.4.3.5)",
            Self::StrokeAdjustment => "stroke adjustment (§10.7.5)",
            Self::DegenerateDashes => "dash array drawing no dash (§8.4.3.6)",
            Self::DeviceGridImage => "image on the device's grid (§11.6.5.2)",
            Self::PastTheLimits => "past ECMA-388 section 18.2's coordinate or point limits",
            Self::NestedTooDeep => "clip or group nesting past ECMA-388 section 18.2's 16",
            Self::TransferFunction => "transfer functions (§10.5)",
            Self::Separation => "spot plates or press conversion (§8.6.6.4, §14.11.5)",
            Self::Unknown => "a display-list construct this writer does not know",
        }
    }
}

/// §10.5's transfer as one affine map per screen component, `T(x) = scale · x + offset`, which the
/// writer applies to each colour it writes rather than to the finished page (ADRs 4897, 4965).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AffineTransfer {
    scale: [f32; 3],
    offset: [f32; 3],
    /// The oracle's own tables, one byte per input, red then green then blue: what a sample of an
    /// image, already a byte, is taken through (ADR 5094).
    tables: [[u8; 256]; 3],
}

impl AffineTransfer {
    /// `colour` through the map, its alpha left alone (§10.5 maps colour components only).
    pub(crate) fn apply(&self, colour: Color) -> Color {
        let [r, g, b] = [colour.r, colour.g, colour.b];
        let mapped =
            |k: usize, value: f32| self.scale[k].mul_add(value, self.offset[k]).clamp(0.0, 1.0);
        Color {
            r: mapped(0, r),
            g: mapped(1, g),
            b: mapped(2, b),
            a: colour.a,
        }
    }

    /// `image` with each sample's colour taken through the oracle's tables, its alpha left alone
    /// (ADR 5094). Exact at a sample drawn as one pixel; where the consumer interpolates or
    /// reduces, a convex combination of samples, the map is the line the tables lie within half a
    /// level of, so the two orders agree within that half level and the rounding after it.
    ///
    /// A grey image stays grey where the three tables agree, since its three channels are one level
    /// and every table answers it alike; any other one-byte image is mapped as the four bytes each
    /// sample stands for, which is its four-byte twin's mapping (ADR 6453).
    pub(crate) fn image(&self, image: &Image) -> Image {
        let [red, green, blue] = &self.tables;
        if image.layout == SampleLayout::Grey && red == green && green == blue {
            let data: Vec<u8> = image
                .data
                .iter()
                .map(|&level| red[usize::from(level)])
                .collect();
            return Image {
                data: data.into(),
                ..image.clone()
            };
        }
        let mut data = image.rgba_samples().into_owned();
        for sample in data.as_chunks_mut::<4>().0 {
            for (value, table) in sample.iter_mut().zip(&self.tables) {
                *value = table[usize::from(*value)];
            }
        }
        Image {
            data: data.into(),
            layout: SampleLayout::Rgba,
            ..image.clone()
        }
    }

    /// `shading` with each stop of its ramp taken through the map, for an axial or a radial
    /// shading, whose gradient brush interpolates its stops linearly as the oracle's ramp does,
    /// so the affine map commutes with the interpolation (ADR 5094); `None` for any other kind.
    pub(crate) fn shading(&self, shading: &pdf_render::Shading) -> Option<pdf_render::Shading> {
        let mapped = |ramp: &pdf_render::Ramp| pdf_render::Ramp {
            stops: ramp
                .stops
                .iter()
                .map(|stop| pdf_render::Stop {
                    at: stop.at,
                    colour: self.apply(stop.colour),
                })
                .collect(),
        };
        let kind = match shading.kind.as_ref() {
            ShadingKind::Axial {
                start,
                end,
                ramp,
                extend,
            } => ShadingKind::Axial {
                start: *start,
                end: *end,
                ramp: mapped(ramp),
                extend: *extend,
            },
            ShadingKind::Radial {
                start,
                start_radius,
                end,
                end_radius,
                ramp,
                extend,
            } => ShadingKind::Radial {
                start: *start,
                start_radius: *start_radius,
                end: *end,
                end_radius: *end_radius,
                ramp: mapped(ramp),
                extend: *extend,
            },
            _ => return None,
        };
        Some(pdf_render::Shading {
            kind: std::sync::Arc::new(kind),
            ..shading.clone()
        })
    }
}

/// Whether `command` is a mark [`affine_transfer`] takes through the map: opaque, under `Normal`,
/// with no mask, and stating its colours where the writer can rewrite them — a solid colour, an
/// image's own samples, an axial or radial shading's ramp, or a group of such marks (ADRs 4965,
/// 5094).
///
/// A soft mask, a blend mode other than `Normal` and an alpha below one each make a pixel more
/// than a convex combination of colours the writer writes, or hand it to the page's default
/// (§11.7.5.2); a mesh's colours are not one ramp, and a shading the oracle rasters
/// (`/Background`, `/AntiAlias`) is its region; each keeps the page the oracle's raster.
fn mapped_mark(command: &Command) -> bool {
    match command {
        Command::Fill {
            paint: Paint::Solid(colour),
            mask: None,
            blend: BlendMode::Normal,
            ..
        }
        | Command::Stroke {
            paint: Paint::Solid(colour),
            mask: None,
            blend: BlendMode::Normal,
            ..
        } => colour.a >= 1.0,
        Command::Fill {
            paint: Paint::Shading(shading),
            mask: None,
            blend: BlendMode::Normal,
            ..
        } => {
            matches!(
                shading.kind.as_ref(),
                ShadingKind::Axial { .. } | ShadingKind::Radial { .. }
            ) && shading.is_opaque()
                && !shading.is_rastered()
        }
        Command::Image {
            image: ImageSource::Decoded(image),
            alpha,
            mask: None,
            blend: BlendMode::Normal,
            ..
        } => *alpha >= 1.0 && image.is_opaque(),
        Command::Group {
            commands,
            alpha,
            mask: None,
            blend: BlendMode::Normal,
            ..
        } => *alpha >= 1.0 && commands.iter().all(mapped_mark),
        _ => false,
    }
}

/// How many elementary marks `commands` holds, a group's counted by its elements: what the
/// interpretation records in the transfer channel, which §11.7.5.2 reads by elementary object
/// and never by group.
fn elementary_marks(commands: &[Command]) -> usize {
    commands
        .iter()
        .map(|command| match command {
            Command::Group { commands, .. } => elementary_marks(commands),
            _ => 1,
        })
        .fold(0, usize::saturating_add)
}

/// The page's transfer as an [`AffineTransfer`] where rewriting each colour is the oracle's page
/// (ADR 4965), or `None`.
///
/// The oracle composites first and maps each finished pixel by the function of its topmost fully
/// opaque object, and by the page's default, the identity, where there is none (§11.7.5.2). A
/// pixel is a convex combination `Σ wᵢ·cᵢ + w₀·paper` of its marks and the paper, so an affine
/// `T` gives `Σ wᵢ·T(cᵢ) + w₀·T(paper)`; the rewritten package gives `Σ wᵢ·T(cᵢ) + w₀·paper`.
/// They agree where:
///
/// - every mark on the page is painted under the one map, so no pixel takes another function
///   and none takes the default under a mark: every command is in the channel's runs, each run
///   under the same map, opaque for every component;
/// - every mark is opaque under `Normal` with no mask — a solid colour, an image's samples, an
///   axial or radial ramp, or a group of these ([`mapped_mark`], ADR 5094) — so the topmost
///   object at each pixel is fully opaque and every colour on the page is one the writer
///   rewrites;
/// - and `w₀·T(paper) = w₀·paper`: the map leaves white white, or the paper's weight is nought at
///   every pixel of `target`'s raster — the page fills whole pixels and the first mark is an opaque
///   fill of a rectangle holding all of them.
///
/// The map is read back from the oracle's own tables, one byte per input: affine where every entry
/// lies within half a level of the line through its two ends.
pub(crate) fn affine_transfer(list: &DisplayList, target: &TargetSpec) -> Option<AffineTransfer> {
    let channel = list.transfers()?;
    let runs = channel.runs();
    let map = runs.first()?.map()?;
    let every_mark_under_it = runs
        .iter()
        .all(|run| run.map() == Some(map) && run.opaque_for().is_none())
        && runs.iter().map(|run| run.shapes().len()).sum::<usize>()
            == elementary_marks(list.commands());
    if !every_mark_under_it || !list.commands().iter().all(mapped_mark) {
        return None;
    }
    let tables: [[u8; 256]; 3] = {
        let mut tables = [[0_u8; 256]; 3];
        for (input, value) in (0..=u8::MAX).enumerate() {
            let mut pixel = [value, value, value, u8::MAX];
            map.apply_to(&mut pixel);
            for (table, mapped) in tables.iter_mut().zip(pixel) {
                if let Some(entry) = table.get_mut(input) {
                    *entry = mapped;
                }
            }
        }
        tables
    };
    let mut scale = [0.0_f32; 3];
    let mut offset = [0.0_f32; 3];
    for ((table, scale), offset) in tables.iter().zip(&mut scale).zip(&mut offset) {
        let (at_nought, at_one) = (f32::from(table[0]), f32::from(table[255]));
        let on_the_line = table.iter().zip(0_u8..=u8::MAX).all(|(entry, input)| {
            let line = (at_one - at_nought).mul_add(f32::from(input) / 255.0, at_nought);
            (f32::from(*entry) - line).abs() <= 0.5
        });
        if !on_the_line {
            return None;
        }
        *scale = (at_one - at_nought) / 255.0;
        *offset = at_nought / 255.0;
    }
    let keeps_white = tables.iter().all(|table| table[255] == u8::MAX);
    // Every pixel of the job's raster, the last column and row included: a page that ends part of
    // the way across a pixel leaves paper in it, which the map takes and a rewritten colour cannot.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a raster's extent, which a target holds under 2^24"
    )]
    let (width, height) = (target.width as f32, target.height as f32);
    let covers_the_raster = |rect: Rect| {
        rect.min.x <= 0.0 && rect.min.y <= 0.0 && rect.max.x >= width && rect.max.y >= height
    };
    let page = list.page_bounds();
    let mut page_outline = pdf_render::Path::new();
    page_outline.push(pdf_render::PathCommand::MoveTo(page.min));
    page_outline.push(pdf_render::PathCommand::LineTo(pdf_render::Point::new(
        page.max.x, page.min.y,
    )));
    page_outline.push(pdf_render::PathCommand::LineTo(page.max));
    page_outline.push(pdf_render::PathCommand::LineTo(pdf_render::Point::new(
        page.min.x, page.max.y,
    )));
    page_outline.push(pdf_render::PathCommand::Close);
    let whole_pixels = pdf_render::device_rectangle(&page_outline, target.transform)
        .is_some_and(covers_the_raster);
    let paper_covered = whole_pixels
        && list
            .commands()
            .first()
            .is_some_and(|command| match command {
                Command::Fill {
                    path, transform, ..
                } => pdf_render::device_rectangle(path, transform.then(target.transform))
                    .is_some_and(covers_the_raster),
                _ => false,
            });
    (keeps_white || paper_covered).then_some(AffineTransfer {
        scale,
        offset,
        tables,
    })
}

/// Why a whole page is a fallback before any of its commands is asked: a state of the list
/// that the oracle applies to everything it composites.
pub(crate) fn page_state(list: &DisplayList, target: &TargetSpec) -> Option<Construct> {
    if list.transfers().is_some() && affine_transfer(list, target).is_none() {
        return Some(Construct::TransferFunction);
    }
    if list.blending().is_some() || list.grey_curve().is_some() || list.colour_cube().is_some() {
        return Some(Construct::BlendingSpace);
    }
    if list.separation().is_some() || list.press_conversion().is_some() {
        return Some(Construct::Separation);
    }
    if list.overprints() {
        return Some(Construct::Overprint);
    }
    None
}

/// What the classification needs besides the command.
pub(crate) struct Context<'a> {
    pub(crate) list: &'a DisplayList,
    pub(crate) target: TargetSpec,
}

/// Whether ECMA-388 states `mask` as it is: section 13.8 reads an opacity mask's alpha channel
/// only, so an alpha mask (§11.6.5.2's `/S /Alpha`) with no transfer function, and nothing that
/// turns a colour into a value, is the one kind written as a visual brush of its own commands.
pub(crate) fn states_as_alpha(mask: &SoftMask) -> bool {
    mask.kind == SoftMaskKind::Alpha
        && mask.transfer.is_none()
        && mask.luminance.is_none()
        && mask.black.is_none()
}

impl Context<'_> {
    /// The first construct in `command` (its elements and its soft mask's commands included) that
    /// the writer does not state, or `None` where every part of it is an exact row.
    ///
    /// `depth` is the number of canvases already open around it.
    pub(crate) fn fallback(&self, command: &Command, depth: usize) -> Option<Construct> {
        let clips = self.clip_depth(blit_clip(self.list, self.target.transform, command));
        let mut own = depth.saturating_add(clips);
        if let Some(mask) = command.mask() {
            let Some(mask) = self.list.soft_mask(mask) else {
                return Some(Construct::Unknown);
            };
            // The mask's canvas.
            own = own.saturating_add(1);
            // An alpha mask's commands are written in a visual's canvas inside its brush; any
            // other mask is the oracle's values as an image brush, and none of its commands is
            // written (ADR 4927).
            if states_as_alpha(mask) {
                let inside = own.saturating_add(1);
                if let Some(found) = mask.commands.iter().find_map(|c| self.fallback(c, inside)) {
                    return Some(found);
                }
            }
        }
        if own > DEEPEST_CANVAS {
            return Some(Construct::NestedTooDeep);
        }
        match command.blend() {
            BlendMode::Normal => {}
            BlendMode::Overprint(_) => return Some(Construct::Overprint),
            _ => return Some(Construct::BlendMode),
        }
        match command {
            Command::Fill {
                path,
                transform,
                paint,
                ..
            } => Self::geometry(path, *transform).or_else(|| match paint {
                Paint::Shading(shading) => {
                    markup::in_element_space(shading, *transform)
                        .ok_or(Construct::Shading)
                        .and_then(|placed| {
                            super::gradient::brush(&placed, *transform, self.target.transform)
                        })
                        .err()
                        .or_else(|| {
                            // A mesh's triangles sit in one more canvas, its brush's visual.
                            let mesh = matches!(shading.kind.as_ref(), ShadingKind::Mesh { .. });
                            (mesh && own >= DEEPEST_CANVAS).then_some(Construct::NestedTooDeep)
                        })
                }
                _ => solid(paint),
            }),
            Command::Stroke {
                path,
                transform,
                stroke,
                paint,
                ..
            } => Self::geometry(path, *transform)
                .or_else(|| solid(paint))
                .or_else(|| self.stroke(path, *transform, stroke)),
            Command::Image {
                image,
                transform,
                alpha,
                ..
            } => self.image(image, *transform, *alpha, own),
            Command::Group {
                commands,
                alpha,
                isolated,
                knockout,
                alpha_is_shape,
                blending,
                ..
            } => {
                if *knockout {
                    return Some(Construct::Knockout);
                }
                if *alpha_is_shape
                    && *isolated
                    && blit_clip(self.list, self.target.transform, command).is_some()
                {
                    return Some(Construct::AlphaIsShapeClipped);
                }
                if blending.is_some() {
                    return Some(Construct::BlendingSpace);
                }
                // A non-isolated group is the same canvas: every element is `Normal` by the time
                // the writer states it, and under B(cb, cs) = cs §11.4.4's removal of the backdrop
                // and the re-compositing cancel (ADR 4895).
                if !markup::representable(*alpha) {
                    return Some(Construct::PastTheLimits);
                }
                let inside = own.saturating_add(1);
                if inside > DEEPEST_CANVAS {
                    return Some(Construct::NestedTooDeep);
                }
                commands.iter().find_map(|c| self.fallback(c, inside))
            }
            // Outside a knockout group a backend may draw the object alone (the variant's own
            // guarantee), and a knockout group is a fallback before its elements are asked.
            Command::Shaped { object, .. } => self.fallback(object, depth),
            _ => Some(Construct::Unknown),
        }
    }

    /// The elements the mesh brushes in `command` add to its page — its own, its group's elements'
    /// and its soft mask's — where the writer states them; the share of the page a page gives up
    /// by drawing the command as its region instead (ADR 4878).
    pub(crate) fn mesh_elements(&self, command: &Command) -> usize {
        let masked = command
            .mask()
            .and_then(|mask| self.list.soft_mask(mask))
            .map_or(0, |mask| {
                mask.commands
                    .iter()
                    .map(|inner| self.mesh_elements(inner))
                    .fold(0, usize::saturating_add)
            });
        let own = match command {
            Command::Fill {
                transform,
                paint: Paint::Shading(shading),
                ..
            } if matches!(shading.kind.as_ref(), ShadingKind::Mesh { .. }) => {
                markup::in_element_space(shading, *transform)
                    .and_then(|placed| {
                        super::gradient::brush(&placed, *transform, self.target.transform).ok()
                    })
                    .map_or(0, |brush| brush.elements)
            }
            Command::Group { commands, .. } => commands
                .iter()
                .map(|inner| self.mesh_elements(inner))
                .fold(0, usize::saturating_add),
            Command::Shaped { object, .. } => self.mesh_elements(object),
            _ => 0,
        };
        own.saturating_add(masked)
    }

    /// How many clip canvases the command's clip chain opens, its rectangles merged ([`links`]).
    fn clip_depth(&self, clip: Option<ClipId>) -> usize {
        links(self.list, self.target.transform, clip)
            .map_or(DEEPEST_CANVAS.saturating_add(1), |links| links.len())
    }

    /// Whether a path and its transform stay within section 18.2's limits.
    fn geometry(path: &pdf_render::Path, transform: pdf_render::Transform) -> Option<Construct> {
        let pdf_render::Transform { a, b, c, d, e, f } = transform;
        let fits = [a, b, c, d, e, f].into_iter().all(markup::representable)
            && markup::path_representable(path)
            && markup::point_count(path) <= markup::MOST_POINTS;
        (!fits).then_some(Construct::PastTheLimits)
    }

    /// The strokes no pen states: §10.7.5's adjustment, the thinnest line [`pen`] has no pen for,
    /// a mixed mitre `figures::mitred_outline` does not state, and the limits of section 18.2.
    fn stroke(
        &self,
        path: &pdf_render::Path,
        transform: pdf_render::Transform,
        stroke: &Stroke,
    ) -> Option<Construct> {
        if stroke.adjust {
            return Some(Construct::StrokeAdjustment);
        }
        let Some(pen) = pen(path, transform, self.target.transform, stroke) else {
            return Some(Construct::ThinnestLine);
        };
        if let Some(found) = Self::geometry(&pen.path, pen.transform) {
            return Some(found);
        }
        let stroke = &pen.stroke;
        if !markup::representable(stroke.width)
            || !markup::representable(stroke.miter_limit)
            || !markup::representable(stroke.dash_phase)
            || !stroke.dash_array.iter().all(|d| markup::representable(*d))
        {
            return Some(Construct::PastTheLimits);
        }
        if !dashes_representable(stroke) {
            return Some(Construct::PastTheLimits);
        }
        if !stroke.dash_array.is_empty()
            && (stroke.dash_array.iter().any(|d| *d < 0.0)
                || stroke.dash_array.iter().sum::<f32>() <= 0.0)
        {
            return Some(Construct::DegenerateDashes);
        }
        let to_device = pen.transform.then(self.target.transform);
        (mitre(&pen.path, stroke) == Mitre::Mixed
            && super::figures::mitred_outline(&pen.path, stroke, to_device).is_none())
        .then_some(Construct::MitreLimit)
    }

    fn image(
        &self,
        image: &ImageSource,
        transform: pdf_render::Transform,
        alpha: f32,
        depth: usize,
    ) -> Option<Construct> {
        let ImageSource::Decoded(image) = image else {
            return Some(Construct::DeviceGridImage);
        };
        let pdf_render::Transform { a, b, c, d, e, f } = transform;
        if ![a, b, c, d, e, f, alpha]
            .into_iter()
            .all(markup::representable)
            || !image.is_consistent()
        {
            return Some(Construct::PastTheLimits);
        }
        // An image the oracle draws by pixel centres is written as those pixels under the image's
        // square as a clip (ADR 4470): one canvas more than its own clips.
        (by_centres(image, transform.then(self.target.transform))
            && depth.saturating_add(1) > DEEPEST_CANVAS)
            .then_some(Construct::NestedTooDeep)
    }
}

/// Whether every dash, gap and the phase stays within Table 18–1's ±10¹² once stated in
/// thicknesses.
///
/// Section 18.6.4 states `StrokeDashArray` and `StrokeDashOffset` in multiples of the stroke's
/// thickness, and the writer divides §8.4.3.6's user-space lengths by the width (`write::pen`): a
/// representable dash under a width near zero is a quotient past what a consumer "SHOULD be able
/// to process" (\[S11.8]), and one past its limits "MUST instantiate an error condition" (\[M11.5]),
/// which loses the page (ADR 4805). Table 18–1 sets no count of dash-gap segments ("No preset
/// limit"), so the array's length is not asked. `stroke.width` is positive here: a stroke of no
/// width is the thinnest line before this is asked.
fn dashes_representable(stroke: &Stroke) -> bool {
    if stroke.dash_array.is_empty() {
        // A solid stroke states no dash and no phase.
        return true;
    }
    let width = f64::from(stroke.width);
    stroke
        .dash_array
        .iter()
        .chain(std::iter::once(&stroke.dash_phase))
        .all(|length| (f64::from(*length) / width).abs() <= f64::from(markup::LARGEST_COORDINATE))
}

/// The clip chain the writer opens around `command` itself: its own, except for an isolated
/// group whose alpha is shape, every one of whose elements is already inside that clip, and no two
/// of whose elements reach one pixel.
///
/// The oracle composes such a group's clip into the group as shape, `min(α, C)` (ADR 0492), and
/// a consumer composes a canvas's clip as a product, `α·C`, with no way to be told otherwise
/// (ADR 4450). Where every element is painted under a chain that passes through the group's clip,
/// §8.5.4's two influences on the group's shape — "the clipping path in effect when each of the
/// objects is painted and by the one in effect at the time the group's results are painted onto
/// its backdrop" — are the same set twice, and §10.7.4's intersection of a set with itself is the
/// set: the group's shape is already inside the clip, so the blit's clip adds nothing a page can
/// show and is not written (ADR 4469).
///
/// On pixels the two agree only where one element reaches a pixel: an element's coverage under a
/// chain through the clip is at most the clip's (ADR 0280's smallest coverage), so `min(α, C)` is
/// `α` there, but two elements that both cover part of an edge pixel accumulate past the clip's
/// coverage, which the oracle's `min` takes back and a consumer's unclipped group does not. Where
/// two elements' pixels meet, the group stays the oracle's region.
pub(crate) fn blit_clip(
    list: &DisplayList,
    to_device: pdf_render::Transform,
    command: &Command,
) -> Option<ClipId> {
    let clip = command.clip()?;
    match command {
        Command::Group {
            commands,
            isolated: true,
            alpha_is_shape: true,
            ..
        } if commands.iter().all(|element| inside(list, element, clip))
            && apart(commands, to_device) =>
        {
            None
        }
        _ => Some(clip),
    }
}

/// Whether no two of `commands` reach one pixel of the job, nor two elements of any group among
/// them: their pixel boxes, a pixel wider on every side for anti-aliasing, do not meet.
fn apart(commands: &[Command], to_device: pdf_render::Transform) -> bool {
    let mut boxes: Vec<[f32; 4]> = Vec::with_capacity(commands.len());
    for command in commands {
        let nested = match command {
            Command::Group { commands, .. } => Some(commands),
            Command::Shaped { object, .. } => match object.as_ref() {
                Command::Group { commands, .. } => Some(commands),
                _ => None,
            },
            _ => None,
        };
        if nested.is_some_and(|inner| !apart(inner, to_device)) {
            return false;
        }
        let Some(rect) = extent(command, to_device) else {
            return false;
        };
        boxes.push([
            rect.min.x.floor() - 1.0,
            rect.min.y.floor() - 1.0,
            rect.max.x.ceil() + 1.0,
            rect.max.y.ceil() + 1.0,
        ]);
    }
    boxes.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut sweep = Sweep::default();
    boxes.into_iter().all(|next| sweep.is_clear_of(next))
}

/// Boxes as `[x0, y0, x1, y1]`, taken in the order of their left sides, no two of which meet.
///
/// Only boxes that do not reach each other's heights are held, so a new one is compared with those
/// at its own heights and with none besides: elements stacked in one column, which all begin before
/// any of them ends, then cost the order of their number and not its square (ADR 10410).
#[derive(Default)]
struct Sweep {
    /// Each box's top and right, by its bottom.
    held: BTreeMap<Height, (f32, f32)>,
    /// How many boxes a new one was compared with, over all of them.
    compared: usize,
}

impl Sweep {
    /// Whether `next` meets none of the boxes before it; it is held where it does not. A box that
    /// is not finite is taken to meet them.
    fn is_clear_of(&mut self, next: [f32; 4]) -> bool {
        let [left, bottom, right, top] = next;
        if !next.iter().all(|side| side.is_finite()) {
            return false;
        }
        while let Some((at, (reach, end))) = self
            .held
            .range(..Height(top))
            .next_back()
            .map(|(at, held)| (*at, *held))
        {
            self.compared = self.compared.saturating_add(1);
            if reach <= bottom {
                break;
            }
            if end > left {
                return false;
            }
            // It ends before this box begins, and so before every later one.
            self.held.remove(&at);
        }
        self.held.insert(Height(bottom), (top, right)).is_none()
    }
}

/// A finite height as a key.
#[derive(Clone, Copy, PartialEq)]
struct Height(f32);

impl Eq for Height {}

impl Ord for Height {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Height {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The command's extent on the job's pixels, a group's the union of its elements'; `None` where a
/// part of it cannot say.
pub(crate) fn extent(command: &Command, to_device: pdf_render::Transform) -> Option<Rect> {
    match command {
        Command::Group { commands, .. } => commands
            .iter()
            .map(|inner| extent(inner, to_device))
            .try_fold(None::<Rect>, |acc, rect| {
                let rect = rect?;
                Some(Some(acc.map_or(rect, |acc| acc.union(rect))))
            })
            .flatten(),
        Command::Shaped { object, .. } => extent(object, to_device),
        _ => command.device_bounds(to_device),
    }
}

/// The most clips a chain is walked through. Each `W` adds one, so no clause bounds a chain;
/// this bounds the walk, and a chain past it is the [`Construct::NestedTooDeep`] region it would
/// be anyway, since its canvases could only fit section 18.2's sixteen as rectangles merged.
const MOST_LINKS: usize = 4_096;

/// One clip canvas the writer opens, for the run of the list's clip chain from `first`
/// (outermost) to `last`: the list's clip `written`, which is the run's only clip, or the one of
/// its axis-aligned rectangles that every other lies around.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) first: ClipId,
    pub(crate) last: ClipId,
    pub(crate) written: ClipId,
}

/// The canvases that state the chain ending at `clip`, outermost first; `None` for a chain that
/// names a clip the list does not hold or runs past [`MOST_LINKS`].
///
/// §8.5.4's clipping region is the intersection of every path in the chain, and where one
/// axis-aligned rectangle lies inside the others, the intersection of the run is that rectangle:
/// the others are written as nothing, and ECMA-388 section 18.2's sixteen nested canvases stop
/// being reached by a stack of the page box, a form's `/BBox` and an annotation's rectangle (ADR
/// 4472). The oracle agrees pixel for pixel: it composes a chain by the smallest coverage (ADR
/// 0280), and a rectangle's coverage of any pixel is no larger than that of a rectangle around it.
/// Rectangles that only cross are not merged — their intersection's corner covers a pixel by a
/// product the oracle's smallest coverage does not draw — and a clip that is not one rectangle
/// stays its own canvas.
pub(crate) fn links(
    list: &DisplayList,
    to_device: pdf_render::Transform,
    clip: Option<ClipId>,
) -> Option<Vec<Link>> {
    links_within(list, to_device, clip, None)
}

/// [`links`] of the part of the chain inside `floor`: the clips from `clip` up to and not including
/// `floor`, which a tiled glyph's `<Path>` already states (ADR 4981). `None` also where `floor` is
/// not in the chain; a `floor` of `None` is the whole chain.
pub(crate) fn links_within(
    list: &DisplayList,
    to_device: pdf_render::Transform,
    clip: Option<ClipId>,
    floor: Option<ClipId>,
) -> Option<Vec<Link>> {
    let mut chain = Vec::new();
    let mut at = clip;
    while let Some(id) = at {
        if Some(id) == floor {
            break;
        }
        if chain.len() >= MOST_LINKS {
            return None;
        }
        chain.push(id);
        at = list.clip(id)?.parent;
    }
    if at != floor {
        return None;
    }
    chain.reverse();
    let mut links: Vec<Link> = Vec::new();
    // The rectangle of the link being built, where it is a run of rectangles.
    let mut inner: Option<Rect> = None;
    for id in chain {
        let rectangle = rectangle(list, to_device, id);
        if let (Some(link), Some(held), Some(new)) = (links.last_mut(), inner, rectangle) {
            if within(new, held) {
                *link = Link {
                    last: id,
                    written: id,
                    ..*link
                };
                inner = Some(new);
                continue;
            }
            if within(held, new) {
                link.last = id;
                continue;
            }
        }
        links.push(Link {
            first: id,
            last: id,
            written: id,
        });
        inner = rectangle;
    }
    Some(links)
}

/// Whether `command` is drawn inside `clip`: `clip` is its own clip or one of that clip's
/// ancestors.
pub(crate) fn within_clip(list: &DisplayList, command: &Command, clip: Option<ClipId>) -> bool {
    let Some(wanted) = clip else {
        return true;
    };
    let mut at = command.clip();
    let mut walked = 0_usize;
    while let Some(id) = at {
        if id == wanted {
            return true;
        }
        walked = walked.saturating_add(1);
        if walked > MOST_LINKS {
            return false;
        }
        at = list.clip(id).and_then(|link| link.parent);
    }
    false
}

/// Whether `inner` lies inside `outer`, edges shared.
fn within(inner: Rect, outer: Rect) -> bool {
    outer.min.x <= inner.min.x
        && outer.min.y <= inner.min.y
        && inner.max.x <= outer.max.x
        && inner.max.y <= outer.max.y
}

/// The clip `id` as one axis-aligned rectangle on the job's pixels, where it is one.
fn rectangle(list: &DisplayList, to_device: pdf_render::Transform, id: ClipId) -> Option<Rect> {
    let clip = list.clip(id)?;
    pdf_render::device_rectangle(&clip.path, clip.transform.then(to_device))
}

/// Whether everything `command` paints is painted under a chain that passes through `clip`.
fn inside(list: &DisplayList, command: &Command, clip: ClipId) -> bool {
    if passes_through(list, command.clip(), clip) {
        return true;
    }
    match command {
        // A group's shape is the union of its elements' (§11.4.4, Table 140), so it lies inside
        // the clip where each of them does.
        Command::Group { commands, .. } => commands.iter().all(|c| inside(list, c, clip)),
        Command::Shaped { object, .. } => inside(list, object, clip),
        _ => false,
    }
}

/// Whether the chain that ends at `from` has `clip` among its links.
fn passes_through(list: &DisplayList, from: Option<ClipId>, clip: ClipId) -> bool {
    let mut at = from;
    let mut links = 0_usize;
    while let Some(id) = at {
        if id == clip {
            return true;
        }
        links = links.saturating_add(1);
        if links > DEEPEST_CANVAS {
            return false;
        }
        at = list.clip(id).and_then(|link| link.parent);
    }
    false
}

/// Whether the oracle draws `image` under `placement` (the unit square onto the job's pixels) by
/// §10.7.4's pixel centres where the read-back, which reads every image as smoothed, would not.
///
/// A consumer resamples as it likes — ECMA-388 states no filter — so such an image is written as
/// the oracle's own samples at whole device pixels (ADR 4470) rather than as its source grid.
pub(crate) fn by_centres(image: &Image, placement: pdf_render::Transform) -> bool {
    let read_back = Image {
        interpolate: true,
        ..image.clone()
    };
    image.is_smoothed(placement) != read_back.is_smoothed(placement)
}

/// Only a solid colour is a brush this writer states (ECMA-388 section 13.2).
fn solid(paint: &Paint) -> Option<Construct> {
    match paint {
        Paint::Solid(color) => (![color.r, color.g, color.b, color.a]
            .into_iter()
            .all(f32::is_finite))
        .then_some(Construct::PastTheLimits),
        _ => Some(Construct::Shading),
    }
}

/// A stroke as the pen the writer states: the path, the transform it is written under, and the
/// line parameters with the width the oracle strokes it at.
pub(crate) struct Pen<'a> {
    /// The command's path, or its device image for a thinnest line stroked in device space.
    pub(crate) path: Cow<'a, pdf_render::Path>,
    /// The command's transform, or the one that places the device image.
    pub(crate) transform: pdf_render::Transform,
    /// The line parameters the oracle draws: a thinnest line one job pixel wide, bevelled.
    pub(crate) stroke: Cow<'a, Stroke>,
}

/// The pen the oracle strokes `path` with under `transform`, or `None` where no pen states it.
///
/// A stroke of positive width is its own pen. The thinnest line, which ISO 32000-2 §8.4.3.2 states
/// as "1 device pixel wide", is a pen one job pixel thick, which is the width the oracle strokes it
/// at ([`Stroke::device_width`]) with the join it draws ([`Stroke::as_drawn`]: "When the line
/// width is zero, the miter length is zero", §8.4.3.5). ECMA-388 has no pen for it to stand on:
/// section 18.1.4 says "\[a] stroke with a width of 0 is treated in the same manner" as a shape of
/// no area, which "does not touch or cover any pixel centers" (ADR 4893).
///
/// Under a transform that stretches some direction more than another no width in the path's
/// space is one pixel every way, and the oracle strokes the path's device image instead
/// ([`pdf_render::device_hairline`], ADR 3333); so does the pen, one unit thick in the space whose
/// transform to the job is a translation. A dash there is cut in the path's own space before the
/// map, which no pen on the device image repeats, and is `None`, as is a transform with no stretch
/// to measure a pixel by.
pub(crate) fn pen<'a>(
    path: &'a pdf_render::Path,
    transform: pdf_render::Transform,
    to_job: pdf_render::Transform,
    stroke: &'a Stroke,
) -> Option<Pen<'a>> {
    let to_device = transform.then(to_job);
    if !stroke.is_thinnest_line(to_device) {
        return (stroke.width > 0.0).then_some(Pen {
            path: Cow::Borrowed(path),
            transform,
            stroke: Cow::Borrowed(stroke),
        });
    }
    let drawn = Stroke {
        width: stroke.device_width(to_device),
        ..stroke.as_drawn(to_device).into_owned()
    };
    let Some(hairline) = pdf_render::device_hairline(path, stroke, transform, to_device) else {
        return Some(Pen {
            path: Cow::Borrowed(path),
            transform,
            stroke: Cow::Owned(drawn),
        });
    };
    if !stroke.dash_array.is_empty() {
        return None;
    }
    Some(Pen {
        path: Cow::Owned(hairline.path),
        transform: hairline.transform,
        stroke: Cow::Owned(Stroke {
            width: 1.0,
            ..drawn
        }),
    })
}

/// How §8.4.3.5's limit falls on a path's mitre joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mitre {
    /// No join is a mitre past the limit: ECMA-388's `StrokeMiterLimit` at the PDF limit clips
    /// none of them, since each tip lies within the limit times half the thickness.
    Kept,
    /// Every mitre join is past the limit: §8.4.3.5 bevels each, which is `Bevel`.
    Bevelled,
    /// Some are kept and some bevelled: ECMA-388 section 18.6.7.3 would clip the second kind
    /// rather than bevel it, so the stroke is its outline, filled (ADR 4894).
    Mixed,
}

pub(crate) fn mitre(path: &pdf_render::Path, stroke: &Stroke) -> Mitre {
    if stroke.join != LineJoin::Miter {
        return Mitre::Kept;
    }
    let every = Stroke {
        miter_limit: f32::MAX,
        ..stroke.clone()
    };
    let sharpest = pdf_render::sharpest_admitted_mitre(path, &every);
    let admitted = pdf_render::sharpest_admitted_mitre(path, stroke);
    match (sharpest, admitted) {
        (None, _) => Mitre::Kept,
        (Some(_), None) => Mitre::Bevelled,
        (Some(sharpest), Some(admitted)) if sharpest <= admitted => Mitre::Kept,
        _ => Mitre::Mixed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sweep's answer over `boxes`, and how many it compared.
    fn swept(mut boxes: Vec<[f32; 4]>) -> (bool, usize) {
        boxes.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut sweep = Sweep::default();
        let clear = boxes.into_iter().all(|next| sweep.is_clear_of(next));
        (clear, sweep.compared)
    }

    /// Review 3174's H20: a column of elements that all begin before any ends.
    #[test]
    fn a_column_of_elements_is_compared_a_few_times_each() {
        let column: Vec<[f32; 4]> = (0..5000_u16)
            .map(|at| {
                let foot = f32::from(at) * 3.0;
                [0.0, foot, 100.0, foot + 2.0]
            })
            .collect();
        let (clear, compared) = swept(column);
        assert!(clear);
        assert!(compared <= 2 * 5000, "{compared} boxes compared");
    }

    /// Against the definition: two boxes meet where they share more than an edge.
    #[test]
    fn the_sweep_answers_as_every_pair_does() {
        let mut state = 7_u32;
        let mut below = |most: u32| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            f32::from(u16::try_from((state >> 16) % most).unwrap_or(0))
        };
        let (mut met, mut clear) = (0, 0);
        for _ in 0..2000 {
            let boxes: Vec<[f32; 4]> = (0..5)
                .map(|_| {
                    let (x, y) = (below(20), below(20));
                    [x, y, x + 1.0 + below(6), y + 1.0 + below(6)]
                })
                .collect();
            let pairs = boxes.iter().enumerate().any(|(index, a)| {
                boxes
                    .iter()
                    .skip(index + 1)
                    .any(|b| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3])
            });
            if pairs {
                met += 1;
            } else {
                clear += 1;
            }
            assert_eq!(swept(boxes.clone()).0, !pairs, "{boxes:?}");
        }
        assert!(met > 100 && clear > 100, "{met} met and {clear} did not");
    }
}
