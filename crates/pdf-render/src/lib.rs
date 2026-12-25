//! Backend-agnostic rendering interface.
//!
//! This crate defines *what* is to be drawn; it contains no rasteriser. Backends
//! (`render-cpu`, `render-gpu`) consume the types defined here and produce pixels.
//!
//! # Why a resolved display list
//!
//! A PDF content stream is a state machine: `q`/`Q` push and pop a graphics state
//! containing the current transformation matrix, clip path, colour, and more. Each
//! drawing operator acts relative to that accumulated state.
//!
//! Passing that model to a backend would force every backend to reimplement the
//! state machine — and to reimplement it *identically*, or the backends would
//! disagree. Instead, the content-stream interpreter resolves the state machine
//! once: every [`Command`] in a [`DisplayList`] carries its absolute transform and
//! an explicit clip reference. Backends therefore contain no PDF semantics at all.
//!
//! This is what makes the CPU backend usable as a correctness oracle for the GPU
//! backend: both consume byte-identical input, so any difference in their output is
//! a backend bug rather than a difference in interpretation.

#![forbid(unsafe_code)]

pub mod backend;
pub mod blending;
pub mod closing;
pub mod collapsed;
pub mod crop;
pub mod dash_bound;
pub mod dash_end;
mod decimal;
pub mod degenerate;
pub mod display_list;
pub mod edge;
pub mod geom;
pub mod grid_fit;
pub mod group_cost;
pub mod joined_sites;
pub mod lattice;
pub mod lattice_reach;
pub mod mask_nesting;
pub mod medium;
pub mod mitre;
pub mod outline;
pub mod paint;
pub mod press_conversion;
pub mod program;
pub mod provenance;
pub mod reach;
pub mod repeat;
pub mod selection;
pub mod separation;
pub mod shading;
pub mod soft_mask;
pub mod strips;
pub mod sub_pixel;
pub mod thin_segment;
pub mod transfer_channel;
pub mod video;

pub use backend::{
    BackendError, Interrupt, MAX_EXTENT, MAX_GROUP_DEPTH, MOST_PATH_EDGES, Raster, RasterFormat,
    Rasterizer, TargetSpec, whole_pixels,
};
pub use blending::{
    BlendingSpace, ColourCube, GreyCurve, resolve as resolve_blending, resolve_cube, resolve_grey,
};
pub use closing::opened_where_a_dash_ends_at_the_close;
pub use collapsed::{
    ClipRegion, CollapsedFill, clip_region, collapsed_by_transform, split_collapsed_fill,
};
pub use crop::cropped_rectangle;
pub use dash_bound::{DashRegion, Dashing, MAX_DASHES, dash_count, dashing, pattern_coverage};
pub use dash_end::extended_to_a_zero_dash_at_the_end;
pub use degenerate::{
    DegenerateStroke, ZERO_DASH, dash_mark, dashes_showing_direction, split_dash_marks,
    split_degenerate, stated_point_mark, zero_dash_length,
};
pub use display_list::{
    Clip, ClipId, Command, DisplayList, DisplayListError, GroupBlending, ListPart, Stated,
};
pub use edge::{
    DeviceRectangles, RECTANGLES_PER_PATH, device_rectangle, device_rectangles, rectangle_coverage,
};
pub use geom::{Path, PathCommand, Point, Rect, Size, Transform};
pub use grid_fit::{GridFit, fitted_centre, fitted_width, grid_fit};
pub use group_cost::{
    MAX_GROUP_BLIT_PIXELS, check_group_blit, check_selected_blit, commands_blit_demand,
    group_blit_demand,
};
pub use joined_sites::{Block, JoinedCell};
pub use lattice::{Lattice, MAX_DISTORTION, TilingType, snap_lattice, snap_steps};
pub use mask_nesting::{check_mask_nesting, mask_depth};
pub use medium::{
    Medium, SURROUND, crop_area, crop_pixels, crop_to_page, impose_on_medium, impose_within,
    medium_bytes, page_area,
};
pub use mitre::{mitre_wedges, sharpest_admitted_mitre};
pub use outline::{marked_bounds, stroked_bounds};
pub use paint::{
    BlendMode, Color, DeferredImage, DeviceHairline, FillRule, Grid, Image, ImageAtDeviceScale,
    ImageSource, LineCap, LineJoin, Overprint, Paint, Reduction, SampleAlpha, SampleLayout, Stroke,
    device_hairline, paint_space, thinnest_line,
};
pub use press_conversion::{InkCube, PressConversion, split as split_onto_press};
pub use program::{ProgramOperator, ProgramRange, ProgramStep, ShadingProgram};
pub use provenance::{
    ColourMark, ColoursInSrgb, GlyphMark, ImageMark, TiledFill, TiledPart, TilingMark,
    UnmarkedGlyphs,
};
pub use reach::MarkBounds;
pub use repeat::{Cell, Mark, Repeats, Tiles, repeated_subpaths, without_subpaths};
pub use selection::{Indexed, Selection, Window};
pub use separation::{SpotColourant, SpotSeparation, resolve as resolve_separation};
pub use shading::{
    ColourGrid, ColoursAtDeviceScale, Corners, DeferredColours, FILTER_SAMPLES,
    MAX_MESH_POINT_TESTS, MAX_PATCH_GRID_CELLS, MAX_PATCH_TRIANGLES, MeshRaster, Patch,
    PatchCorners, PatchGrid, PatchMesh, Radial, RadialRaster, Ramp, Shading, ShadingKind,
    ShadingRaster, Stop, SurfacePatch, Triangle, blend_parameter,
};
pub use soft_mask::{BlackHalf, Luminance, SoftMask, SoftMaskId, SoftMaskKind, Transfer};
pub use strips::{
    PlannedFill, PlannedMark, PlannedStroke, StripInputs, command_extents, replay_ratio, row_costs,
    strip_boundaries, strip_boundaries_avoiding, strip_inputs, unsplittable_rows,
    unsplittable_rows_and_freed_fills, unsplittable_rows_where,
};
pub use sub_pixel::{
    EnlargedMark, PointMark, SubPixelBand, band_substitute_width, enlarged_mark, enlarged_mark_at,
    expressible_coverage, marks_in_their_pixels, only_flat_subpaths, pixel_containing, point_mark,
    sub_pixel_bands, sub_pixel_caps, substitute_width, substitute_width_across, unmeasurable_width,
};
pub use thin_segment::{
    InkBox, PixelBlock, THIN_SEGMENT_BLOCK, ThinDots, ThinSegment, disc_in_triangle, segment_ends,
    thin_dots, thin_segment,
};
pub use transfer_channel::{
    OpaqueFor, TransferBuilder, TransferChannel, TransferDevice, TransferMap, TransferRun,
    resolve_converted_transfers, resolve_press_transfers, resolve_transfers, shape_of,
};
