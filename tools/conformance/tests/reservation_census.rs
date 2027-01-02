//! Review 2498's C7 gate (R03, ADR 6263): no reservation in the reader crates is sized from a
//! count the file declares before a bound is asked.
//!
//! # The rule
//!
//! A **site** is a call that reserves memory up front from a size: `with_capacity(<size>)`,
//! `vec![<value>; <size>]`, or `shared_raster(<size>)`. The last is the image decoders' one
//! reservation of a raster, made as the shared slice the display list keeps (ADR 6349); its own
//! body is a shape this census cannot read (below), so the helper is named here rather than the
//! reservations it took over leaving the census. The population is `repair_census`'s, from the one
//! statement of it both read (`test-support/reader_sources.rs`, ADR 9785): every Rust source of
//! `pdf-syntax`, `pdf-model`, `pdf-font`, `pdf-colour` and `xfa-form` but their test code, each test
//! item to its own end and the code after it read again, and their writers, which size what this
//! program emits rather than what a file states. A site is **accounted for** when
//!
//! - its size is **length arithmetic**: built only from `.len()` of something already in memory,
//!   this program's constants and integer literals, under the arithmetic that cannot make a length
//!   larger than a multiple of itself (`saturating_add`, `saturating_mul`, `saturating_sub`,
//!   `min`, `max`, `from`, `div_ceil`, and `+ - * /`) — a reservation the size of what was
//!   already read is no larger than what was read. Every value in it is a length or a constant: a
//!   name that is neither — `declared.max(1)`, `row_len.min(data.len())` — makes the size one to be
//!   read, however many lengths stand beside it; or
//! - it is listed in [`READ`] under its file and its size, with the reading that found where the
//!   size comes from: a constant, a length one hop away, a count the file declares and the bound
//!   asked before the reservation (and where), or a field whose width is the bound.
//!
//! A site sized from a declared count with no bound asked first is not listed: it is a finding of
//! review 2498's R03, and it is fixed — the bound asked before the reservation — rather than
//! entered. The census holds those at zero.
//!
//! # Why a list, and not a marker beside each site
//!
//! `repair_census` accounts for a site by a comment beside it. The review proposed this gate in
//! the shape of A979's allowlist instead, and the reason holds: a reservation's provenance is
//! most often one or two hops away (a `count` read three lines up, a caller's argument), so its
//! reading is a sentence about the function rather than about the line, and the list keeps the
//! readings in one place a reviewer reads whole. An entry is keyed by its file and its size as
//! written, not by its line, so an edit elsewhere in the file does not move it; an entry no site
//! answers fails as stale, so the list cannot outlive what it reads.
//!
//! # What it cannot see
//!
//! A reservation in another shape — `reserve(n)`, `resize(n, _)`, `repeat(_).take(n).collect()`
//! — is outside the rule, and a listed reading is proximity to the truth, not a proof of it: the
//! list is what a person read, and a changed function whose size expression did not change keeps
//! its entry. A size that is length arithmetic over a length the file declares (a `Vec` built by
//! pushing as many entries as a header claims) is bounded by what was pushed, which is the
//! reader's own loop's business and `repair_census`'s and the hostile-shape suites', not this one.

#![expect(
    clippy::panic,
    reason = "test code: a census that cannot read the tree it counts has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::fs;
use std::path::Path;

#[path = "../test-support/reader_sources.rs"]
mod reader_sources;

use reader_sources::{CENSUSED, code_lines, outside_the_population, sources};

/// The methods length arithmetic may call.
const ARITHMETIC: [&str; 9] = [
    "len",
    "saturating_add",
    "saturating_mul",
    "saturating_sub",
    "min",
    "max",
    "from",
    "div_ceil",
    "checked_add",
];

/// Every site whose size is not length arithmetic, by file under `crates/` and size as written
/// (whitespace collapsed), with what its reading found. One entry a site: two sites of one file
/// with the same size are two entries.
const READ: &[(&str, &str, &str)] = &[
    (
        "pdf-model/src/page.rs",
        "self.count.saturating_add(self.added.len())",
        "bounded: eight bytes of a page, the pages being those the tree's walk found inside its own budget and those a person added, each held already",
    ),
    (
        "pdf-model/src/page_tree_edit/arrange.rs",
        "was",
        "bounded: the length of the node's list of children, which was held in memory until this line",
    ),
    (
        "pdf-model/src/xfa/bmp.rs",
        "reserved",
        "bounded: four bytes a pixel, the pixels refused past the caller's max_pixels in info() and the rows checked inside the data just above (bmp.rs:186)",
    ),
    (
        "pdf-model/src/xfa/generated/drawing/picture.rs",
        "size",
        "bounded: the PNG decoder's output buffer, refused past budget = MAX_SAMPLES * 4 bytes just above (picture.rs:195)",
    ),
    (
        "pdf-model/src/xfa/gif.rs",
        "reserved",
        "bounded: four bytes a pixel of the logical screen, its pixels refused past the caller's max_pixels just above (gif.rs, decode)",
    ),
    (
        "pdf-model/src/xfa/gif.rs",
        "reserved / 4",
        "bounded: one byte a pixel of the same screen (gif.rs, decode)",
    ),
    (
        "pdf-model/src/xfa/gif.rs",
        "wanted",
        "bounded: an image's pixels, its area checked inside the screen and the images' sum refused past max_pixels in Screen::image before Lzw::decode is called",
    ),
    (
        "pdf-model/src/xfa/tiff.rs",
        "reserved",
        "bounded: four bytes a pixel, the pixels refused past the caller's max_pixels from the directory before any strip (tiff.rs, decode)",
    ),
    (
        "pdf-model/src/xfa/tiff.rs",
        "needed",
        "bounded: one strip's rows' bytes, at most three bytes a pixel of an image max_pixels bounded (tiff.rs, decode then pack_bits)",
    ),
    (
        "pdf-syntax/src/crypt.rs",
        "padded",
        "written: AES-CBC output sized from data.len() rounded to the block (crypt.rs:2029)",
    ),
    (
        "pdf-syntax/src/document/decoding.rs",
        "most",
        "bounded: only after decoded_within(most) said TooLarge; callers: image grid <= MAX_SAMPLES (image.rs:93, dispatch.rs:70), fn MAX_SAMPLES (function.rs:1117), MAX_HIVAL (parsing.rs:14)",
    ),
    (
        "pdf-syntax/src/filter.rs",
        "initial",
        "bounded: min(ceiling) where ceiling = max_stream_len+1 (filter.rs:3097,3102)",
    ),
    (
        "pdf-syntax/src/xref.rs",
        "in_use",
        "bounded: entries.len() of a classic section's entries already read and held (Statements::of_classic)",
    ),
    (
        "pdf-model/src/aform/number.rs",
        "pad.saturating_add(1)",
        "written: zero padding when formatting a number; pad from an f64 decimal exponent (<= ~330), number.rs:258",
    ),
    (
        "pdf-model/src/colourants.rs",
        "arity",
        "length: arity = DeviceN names.len() (colourants.rs:559)",
    ),
    (
        "pdf-model/src/content/divide.rs",
        "run.list.clip_count()",
        "length: clip_count() of a display list already built",
    ),
    (
        "pdf-model/src/content/transparency/into_parent.rs",
        "side.pow(3)",
        "constant: INTO_PARENT_SIDE cubed (into_parent.rs:117)",
    ),
    (
        "pdf-model/src/image/combine.rs",
        "pixel_row.saturating_mul(height_usize)",
        "bounded: combined grid <= MAX_SAMPLES (image.rs:93) via combined_grid mask.rs:69, asked soft_mask.rs:212,920 / mask.rs:378; device path cells() device_scale.rs:154",
    ),
    (
        "pdf-model/src/image/combine.rs",
        "usize::try_from(to_w.saturating_mul(to_h)).unwrap_or(0)",
        "length: to grid = parent raster already in memory (jpx.rs:445, soft_mask.rs:414)",
    ),
    (
        "pdf-model/src/image/convert.rs",
        "slots",
        "bounded: slots clamped to MAX_SLOTS (1<<18) at convert.rs:308",
    ),
    (
        "pdf-model/src/image/convert.rs",
        "slots",
        "bounded: slots clamped to MAX_SLOTS (1<<18) at convert.rs:308",
    ),
    (
        "pdf-model/src/image/convert.rs",
        "slots",
        "bounded: key_bits.min(EXACT_KEY_BITS=16) at convert.rs:328",
    ),
    (
        "pdf-model/src/image/convert.rs",
        "slots",
        "bounded: key_bits.min(EXACT_KEY_BITS=16) at convert.rs:328",
    ),
    (
        "pdf-model/src/image/device_scale.rs",
        "(cells.width as usize).saturating_mul(cells.height as usize).saturating_mul(4)",
        "bounded: cells() halves until width*height <= PREFER_DEVICE_SCALE_ABOVE (device_scale.rs:154)",
    ),
    (
        "pdf-model/src/image/jpx.rs",
        "raster.data.len().checked_div(pixel_bytes).unwrap_or(0)",
        "length: raster.data.len() / pixel_bytes",
    ),
    (
        "pdf-model/src/image/jpx.rs",
        "pixels.saturating_mul(4)",
        "length: raster.width*height, checked against the payload length by the sandbox decoder (protocol.rs:~1245)",
    ),
    (
        "pdf-model/src/image/jpx.rs",
        "components",
        "bounded: raster.components is a u8",
    ),
    (
        "pdf-model/src/image/mask.rs",
        "components",
        "length: components of the colour space, values.len() == 2*components checked at mask.rs:258",
    ),
    (
        "pdf-model/src/image/soft_mask.rs",
        "count",
        "bounded: width*height <= MAX_SAMPLES (image.rs:93) asked at soft_mask.rs:501",
    ),
    (
        "pdf-model/src/image/space.rs",
        "space.components()",
        "length: space.components(): names-array length / fixed family count / profile channels",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "pixels.saturating_mul(4)",
        "bounded: width*height <= MAX_SAMPLES (2^28, image.rs:93) asked at dispatch.rs:70/863; codec callers use decoded raster dims",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "pixel_row.saturating_mul(height)",
        "bounded: width*height <= MAX_SAMPLES (2^28, image.rs:93) asked at dispatch.rs:70/863; codec callers use decoded raster dims",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "pixel_row.saturating_mul(height)",
        "bounded: width*height <= MAX_SAMPLES (2^28, image.rs:93) asked at dispatch.rs:70/863; codec callers use decoded raster dims",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "per_byte.saturating_mul(256).saturating_mul(BYTES)",
        "constant: per_byte (<= 8) * 256 * BYTES (1 or 4)",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "width.saturating_mul(height)",
        "bounded: width*height <= MAX_SAMPLES (2^28, image.rs:93) asked at dispatch before any route; sixteen_bit_grey's one byte a sample",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "pixel_row.saturating_mul(height)",
        "bounded: width*height <= MAX_SAMPLES (2^28, image.rs:93) asked at dispatch.rs:70/863; codec callers use decoded raster dims",
    ),
    (
        "pdf-model/src/image/unpack.rs",
        "row_bytes.saturating_mul(height as usize)",
        "length: pack_bits: width*height of a decoded raster in memory (sole caller jpx.rs:652)",
    ),
    (
        "pdf-model/src/image/mask.rs",
        "rows.bytes()",
        "length: a window of a stencil plane already in memory, placed inside it by Window::within (mask.rs StencilPlane::kept)",
    ),
    (
        "pdf-model/src/image/visible.rs",
        "to.checked_sub(from)?.checked_mul(bottom.checked_sub(top)?)?",
        "length: a window of rows and columns inside a decoded raster already in memory, at most half its length (visible.rs window)",
    ),
    (
        "pdf-model/src/jpeg2000.rs",
        "usize::from(image.components)",
        "bounded: image.components is a u16 from the codestream: at most 65 535 entries by type",
    ),
    (
        "pdf-model/src/media/container.rs",
        "count",
        "bounded: count (stsz sample count read at :1009) > MAX_MARKERS (4096, container.rs:86) refused at :1010",
    ),
    (
        "pdf-model/src/media/container.rs",
        "count",
        "length: count = sizes.len() (container.rs:947), itself bounded at :1010",
    ),
    (
        "pdf-model/src/media/wave.rs",
        "file_len",
        "written: RIFF file sized from samples.len(); file_len > limit refused at wave.rs:342",
    ),
    (
        "pdf-model/src/pdfua/tables.rs",
        "rows.saturating_add(1)",
        "length: self.rows.len() of the table already collected (tables.rs:112)",
    ),
    (
        "pdf-model/src/view/field_name.rs",
        "self.0.depth",
        "length: depth of the already-built name chain (field_name.rs:87)",
    ),
    (
        "pdf-model/src/view/fields.rs",
        "used",
        "length: sum of partial-name lengths already collected (fields.rs:1395)",
    ),
    (
        "pdf-model/src/view/scripts/queries.rs",
        "count.min(MAX_WORD_PAGES)",
        "bounded: count.min(MAX_WORD_PAGES) at queries.rs:190",
    ),
    (
        "pdf-model/src/xfa/calculate/activate.rs",
        "count",
        "length: count = template.container_count() (activate.rs:1120)",
    ),
    (
        "pdf-model/src/xfa/calculate/activate.rs",
        "count",
        "length: count = self.calculations.len() (activate.rs:2253)",
    ),
    (
        "pdf-model/src/xfa/calculate/activate.rs",
        "count",
        "length: count = self.calculations.len() (activate.rs:2253)",
    ),
    (
        "pdf-model/src/xfa/calculate/activate.rs",
        "count",
        "length: count = self.calculations.len() (activate.rs:2253)",
    ),
    (
        "pdf-model/src/xfa/calculate.rs",
        "size",
        "length: template.container_count() = containers.len() (calculate.rs:251; xfa-form template.rs:860)",
    ),
    (
        "pdf-model/src/xfa/calculate.rs",
        "size",
        "length: template.container_count() = containers.len() (calculate.rs:251; xfa-form template.rs:860)",
    ),
    (
        "pdf-model/src/xfa/calculate.rs",
        "size",
        "length: template.container_count() = containers.len() (calculate.rs:251; xfa-form template.rs:860)",
    ),
    (
        "pdf-model/src/xmp.rs",
        "text.len().saturating_add(extra)",
        "length: text.len() + lengths of insertions already built (xmp.rs:2016)",
    ),
    (
        "pdf-font/src/cff.rs",
        "STANDARD_STRINGS.saturating_add(strings)",
        "bounded: STANDARD_STRINGS + String INDEX count (Card16 in CFF, cff.rs:157): at most ~65 926 slots by type",
    ),
    (
        "pdf-font/src/cff_cids_given.rs",
        "capacity",
        "length: charstrings.len() + cids.len() (cff_cids_given.rs:310)",
    ),
    (
        "pdf-font/src/cff_cids_given.rs",
        "capacity",
        "length: charstrings.len() + cids.len() (cff_cids_given.rs:310)",
    ),
    (
        "pdf-font/src/cff_conformance.rs",
        "glyphs",
        "bounded: the CharStrings INDEX's item count, a Card16 (cff_conformance.rs's `located`): at most 65 535 by type",
    ),
    (
        "pdf-font/src/cff_reals.rs",
        "count",
        "bounded: CFF INDEX count is a u16 (cff_reals.rs:271): at most 65 535 by type",
    ),
    (
        "pdf-font/src/cff_rekeyed.rs",
        "top_length",
        "written: length of the top DICT this function writes (cff_rekeyed.rs:190)",
    ),
    (
        "pdf-font/src/modified_name.rs",
        "count",
        "bounded: CFF INDEX count is a u16 (modified_name.rs:204): at most 65 535 by type",
    ),
    (
        "pdf-font/src/predefined.rs",
        "plain",
        "constant: plain size of a compiled-in table entry (predefined.rs:364)",
    ),
    (
        "pdf-font/src/provider.rs",
        "count",
        "bounded: count must equal rest.len()/4 of the slice in hand, checked at provider.rs:385 (broker protocol)",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "glyf_length",
        "length: glyf_length; data.get(glyf_at..+glyf_length) must succeed first (sfnt.rs:661)",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "entries",
        "bounded: entries = numGlyphs (u16)+1, entries*width <= loca_length asked at sfnt.rs:640",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "offsets.len().checked_mul(4)?",
        "length: offsets.len() of the table being written",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "entries",
        "bounded: entries = numGlyphs (u16)+1, entries*2 <= loca_length asked at sfnt.rs:753",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "entries.checked_mul(4)?",
        "bounded: entries = numGlyphs (u16)+1 (sfnt.rs:752), offsets already walked",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "count",
        "bounded: count = segCountX2/2, a u16 halved (sfnt.rs:904-905): at most 32 767 by type",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "points",
        "bounded: points = u16 + 1 read from the glyph (sfnt.rs:998): at most 65 536 by type",
    ),
    (
        "pdf-font/src/sfnt.rs",
        "glyphs.checked_mul(4)?",
        "bounded: glyphs = maxp numGlyphs u16 (sfnt.rs:1190): at most 65 535*4 by type",
    ),
    (
        "pdf-font/src/stretch.rs",
        "count.saturating_add(1)",
        "bounded: maxp numGlyphs is a u16 (stretch.rs:133): at most 65 536 entries by type",
    ),
    (
        "pdf-font/src/stretch.rs",
        "count",
        "bounded: maxp numGlyphs is a u16 (stretch.rs:133): at most 65 536 entries by type",
    ),
    (
        "pdf-font/src/stretch.rs",
        "count.saturating_mul(4)",
        "bounded: maxp numGlyphs is a u16 (stretch.rs:133): at most 65 536 entries by type",
    ),
    (
        "pdf-font/src/stretch.rs",
        "points",
        "bounded: points = endPtsOfContours u16 + 1 (stretch.rs:341): at most 65 536 by type",
    ),
    (
        "pdf-font/src/stretch.rs",
        "points",
        "bounded: points = endPtsOfContours u16 + 1 (stretch.rs:341): at most 65 536 by type",
    ),
    (
        "pdf-font/src/stretch.rs",
        "points.saturating_mul(2)",
        "bounded: points = endPtsOfContours u16 + 1 (stretch.rs:341): at most 65 536 by type",
    ),
    (
        "pdf-font/src/type1_glyphs_given.rs",
        "size",
        "bounded: size accumulated from glyph writes, > MOST_BYTES_WRITTEN refused at type1_glyphs_given.rs:143",
    ),
    (
        "pdf-font/src/type1_glyphs_given.rs",
        "leading",
        "bounded: leading (lenIV from the font) > MOST_BYTES_WRITTEN refused at type1_glyphs_given.rs:959",
    ),
    (
        "pdf-font/src/type1_to_cff.rs",
        "top_length",
        "written: length of the top DICT this function writes (type1_to_cff.rs:202)",
    ),
    (
        "pdf-font/src/type1_to_cff.rs",
        "font_dict_length",
        "written: length of the font DICT this function writes (type1_to_cff.rs:216)",
    ),
    (
        "pdf-font/src/type1_to_cff.rs",
        "usize::try_from(private_at).unwrap_or_default().saturating_add(PRIVATE.len())",
        "written: CFF output sized from offsets this writer computed, held to i32 range (type1_to_cff.rs:226)",
    ),
    (
        "xfa-form/src/template/prototype.rs",
        "original",
        "length: tree.elements.len() (prototype.rs:130)",
    ),
    (
        "xfa-form/src/template/prototype.rs",
        "original",
        "length: tree.elements.len() (prototype.rs:130)",
    ),
    (
        "xfa-form/src/xml.rs",
        "element.end.saturating_sub(element.start)",
        "length: element.end - element.start, offsets into the XML text already in memory",
    ),
    (
        "pdf-syntax/src/filter.rs",
        "row_len.min(data.len())",
        "bounded: the lesser of the declared row and data.len() (filter.rs, the predictor's zero row; ADR 0795)",
    ),
    (
        "pdf-syntax/src/file.rs",
        "COPY_WINDOW.min(length)",
        "bounded: the lesser of a constant 64 KiB and the file's own length (file.rs, FileBytes::in_windows; ADR 10158)",
    ),
    (
        "pdf-model/src/variable_text.rs",
        "usize::from(highest).saturating_add(1).saturating_mul(2)",
        "bounded: two bytes for each CID up to the highest of an embedded face, a u16",
    ),
    (
        "pdf-model/src/variable_text.rs",
        "count",
        "length: codes.len() (Order::of)",
    ),
    (
        "pdf-model/src/variable_text.rs",
        "count",
        "length: levels.len() (Order::from_visual)",
    ),
    (
        "pdf-font/src/cff.rs",
        "count",
        "bounded: a CFF INDEX's count is a Card16, so at most 65 535 ranges (index_ranges)",
    ),
    (
        "pdf-font/src/cff.rs",
        "count",
        "bounded: a CFF INDEX's count is a Card16, so at most 65 535 slices (index_items)",
    ),
    (
        "pdf-colour/src/colour/inks_profile.rs",
        "size",
        "written: the profile this function writes, sized from the blocks it lays out",
    ),
    (
        "pdf-colour/src/colour/inks_profile.rs",
        "52 + 2 * (lut.samples.len() + lut.input_curve.len() * usize::from(lut.inputs) + 8)",
        "written: a lut16Type of the table built here, its inputs three or four",
    ),
    (
        "pdf-colour/src/colour/inks_profile.rs",
        "side.pow(4) * 3",
        "constant: A2B_SIDE to the fourth, the one side build is given outside its tests",
    ),
    (
        "pdf-colour/src/colour/inks_profile.rs",
        "side.pow(3) * 4",
        "constant: B2A_SIDE cubed, the one side build is given outside its tests",
    ),
    (
        "pdf-colour/src/colour/press.rs",
        "side.checked_pow(4)?",
        "constant: PRESS_SIDE to the fourth (Press::luminance)",
    ),
    (
        "pdf-colour/src/colour/press.rs",
        "side.checked_pow(4)?",
        "constant: PRESS_SIDE to the fourth (sample_press)",
    ),
    (
        "pdf-colour/src/colour/queries.rs",
        "self.components()",
        "constant: one or three, the arm being the grey and RGB families alone (initial_colour)",
    ),
    (
        "pdf-colour/src/colour/queries.rs",
        "*inputs",
        "length: one for a Separation, and names.len() of the DeviceN array already read (separation.rs)",
    ),
    (
        "pdf-colour/src/colour/rgb_route.rs",
        "side.pow(3)",
        "constant: RGB_TABLE_SIDE cubed (the inward grid)",
    ),
    (
        "pdf-colour/src/colour/rgb_route.rs",
        "side.pow(3)",
        "constant: INWARD_CURVED_SIDE cubed",
    ),
    (
        "pdf-colour/src/colour/rgb_route.rs",
        "side.pow(3)",
        "constant: RGB_TABLE_SIDE cubed (luminance)",
    ),
    (
        "pdf-colour/src/function.rs",
        "total",
        "bounded: a sampled function's samples, refused past MAX_SAMPLES, charged to the budget and held by the decoded data, all just above",
    ),
    (
        "pdf-colour/src/function.rs",
        "inputs.min(MAX_VALUES)",
        "bounded: MAX_VALUES (fold_constants)",
    ),
    (
        "pdf-colour/src/function.rs",
        "inputs.min(MAX_VALUES)",
        "bounded: MAX_VALUES (the sorts of a program's stack)",
    ),
    (
        "pdf-colour/src/function.rs",
        "inputs.min(MAX_VALUES)",
        "bounded: MAX_VALUES (faults_excluded)",
    ),
    (
        "pdf-colour/src/function/cubic_spline.rs",
        "stride.saturating_mul(widened_line).saturating_mul(beyond)",
        "bounded: at most coefficient_count, refused past MAX_COEFFICIENTS and charged to the budget before coefficients is called (function.rs, the /Order 3 arm)",
    ),
    (
        "pdf-colour/src/function/cubic_spline.rs",
        "line",
        "bounded: one side of the same table",
    ),
    (
        "pdf-colour/src/function/cubic_spline.rs",
        "widened_line",
        "bounded: one side of the same table, two longer",
    ),
    (
        "pdf-colour/src/function/cubic_spline.rs",
        "n",
        "length: y.len() (widen_line)",
    ),
    (
        "pdf-colour/src/function/cubic_spline.rs",
        "unknowns",
        "length: y.len() less four (widen_line)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "count",
        "bounded: a profile's tag count, refused past MAX_TAGS just above",
    ),
    (
        "pdf-colour/src/icc.rs",
        "count",
        "bounded: a curve's points, refused past MAX_CURVE_POINTS and held by the tag's bytes just above (parse_curve)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "inputs",
        "bounded: an mft table's input channels, a byte refused past 8 (parse_mft, the input tables)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "input_entries",
        "bounded: 256 or a u16, the tables held by the tag's bytes just above (parse_mft)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "total",
        "bounded: a CLUT refused past MAX_CLUT and held by the tag's bytes just above (parse_mft)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "outputs",
        "bounded: a byte's output channels, their tables held by the tag's bytes just above (parse_mft)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "output_entries",
        "bounded: 256 or a u16, the tables held by the tag's bytes just above (parse_mft)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "inputs",
        "bounded: the same byte refused past 8 (parse_mft, the grid)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "inputs",
        "bounded: a v4 table's input channels, a byte refused past 8 in parse_v4_table (parse_clut)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "total",
        "bounded: a CLUT refused past MAX_CLUT and held by the tag's bytes just above (parse_clut)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "count",
        "bounded: a v4 table's channels, a byte (parse_v4_table, an absent curve set)",
    ),
    (
        "pdf-colour/src/icc.rs",
        "count",
        "bounded: a v4 table's channels, a byte (parse_v4_table, a curve set)",
    ),
    (
        "pdf-colour/src/mesh.rs",
        "reader.components",
        "length: no longer than the /Decode array already read, or the mesh is refused (Color)",
    ),
    (
        "pdf-colour/src/mesh.rs",
        "reader.components",
        "length: no longer than the /Decode array already read, or the mesh is refused (Components)",
    ),
    (
        "pdf-colour/src/mesh.rs",
        "(cells.0 as usize).saturating_add(1).saturating_mul((cells.1 as usize).saturating_add(1))",
        "bounded: neither side past MAX_PATCH_GRID_CELLS, and the lattice charged to the mesh's conversions before the call",
    ),
    (
        "pdf-colour/src/mesh.rs",
        "per_row.min(carried)",
        "bounded: the lesser of /VerticesPerRow and the vertices the bits left can carry, just above (ADR 4329)",
    ),
    (
        "pdf-colour/src/shading.rs",
        "total",
        "bounded: a block of a grid halved until it is within MAX_FUNCTION_CELLS (cells_within_budget)",
    ),
];

/// What follows an opening bracket in `text` up to the bracket that closes it.
fn bracketed(text: &str) -> &str {
    let mut depth: usize = 1;
    for (at, character) in text.char_indices() {
        match character {
            '(' | '[' | '{' => depth = depth.saturating_add(1),
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &text[..at];
                }
            }
            _ => {}
        }
    }
    text
}

/// The size of a `vec![value; size]`'s body: what follows its top-level `;`, if it has one.
fn repeated_size(body: &str) -> Option<&str> {
    let mut depth: usize = 0;
    for (at, character) in body.char_indices() {
        match character {
            '(' | '[' | '{' => depth = depth.saturating_add(1),
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => return Some(&body[at.saturating_add(1)..]),
            _ => {}
        }
    }
    None
}

/// Every size the code in `lines` reserves, their comments cut off, as `(line number, size with whitespace collapsed)`.
fn sizes(lines: &[&str]) -> Vec<(usize, String)> {
    let joined = lines
        .iter()
        .map(|line| line.split_once("//").map_or(*line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n");
    let mut found = Vec::new();
    for (opener, repeated) in [
        ("with_capacity(", false),
        ("vec![", true),
        ("shared_raster(", false),
    ] {
        let mut from = 0;
        while let Some(offset) = joined[from..].find(opener) {
            let start = from.saturating_add(offset).saturating_add(opener.len());
            from = start;
            // A definition of a method so named is no reservation.
            if joined[..start.saturating_sub(opener.len())].ends_with("fn ") {
                continue;
            }
            let body = bracketed(&joined[start..]);
            let size = if repeated {
                repeated_size(body)
            } else {
                Some(body)
            };
            if let Some(size) = size {
                let line = joined[..start].matches('\n').count().saturating_add(1);
                let size = size
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .replace(" .", ".")
                    .replace("( ", "(")
                    .replace(" )", ")");
                found.push((line, size.trim_end_matches(',').trim().to_owned()));
            }
        }
    }
    found.sort();
    found
}

/// How many bytes of `rest` are the fields and the `.len()` that end a length whose first name was
/// just read — `.entries.len()` after `self` — or `None` where they are anything else.
fn length_of_a_field(rest: &str) -> Option<usize> {
    const LENGTH: &str = ".len()";
    let end = rest.find(LENGTH)?;
    rest[..end]
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        .then(|| end.saturating_add(LENGTH.len()))
}

/// Whether `size` is length arithmetic, by the rule this file's comment states.
fn length_arithmetic(size: &str) -> bool {
    let bytes = size.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let character = bytes[at];
        if character.is_ascii_alphabetic() || character == b'_' {
            let start = at;
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at = at.saturating_add(1);
            }
            let word = &size[start..at];
            let called = bytes.get(at) == Some(&b'(');
            let method = start > 0 && matches!(bytes[start.saturating_sub(1)], b'.' | b':');
            let receiver = bytes.get(at) == Some(&b'.') || size[at..].starts_with("::");
            let constant = word
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            let type_name = word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                || matches!(word, "usize" | "u8" | "u16" | "u32" | "u64");
            if method && called {
                if !ARITHMETIC.contains(&word) {
                    return false;
                }
            } else if constant || (type_name && (receiver || called)) {
                // A constant of this program, or a type a conversion is named through.
            } else if let Some(length) = length_of_a_field(&size[at..]) {
                at = at.saturating_add(length);
            } else {
                return false;
            }
        } else if character.is_ascii_digit() {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at = at.saturating_add(1);
            }
        } else if b"().+-*/:, ".contains(&character) {
            at = at.saturating_add(1);
        } else {
            return false;
        }
    }
    true
}

/// Every site of the population not length arithmetic, as `(file under crates/, line, size)`.
fn census(root: &Path) -> Vec<(String, usize, String)> {
    let mut unlisted = Vec::new();
    for krate in CENSUSED {
        let mut files = Vec::new();
        sources(&root.join(format!("crates/{krate}/src")), &mut files);
        files.sort();
        for path in files {
            let relative = path
                .strip_prefix(root.join("crates"))
                .unwrap_or_else(|_| panic!("{} is under crates/", path.display()))
                .to_string_lossy()
                .replace('\\', "/");
            if outside_the_population(&relative) {
                continue;
            }
            let source = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
            for (line, size) in sizes(&code_lines(&source)) {
                if !length_arithmetic(&size) {
                    unlisted.push((relative.clone(), line, size));
                }
            }
        }
    }
    unlisted
}

#[test]
fn every_reservation_is_length_arithmetic_or_read_with_its_bound() {
    let root = conformance::workspace_root();
    let mut entries: Vec<(&str, &str)> =
        READ.iter().map(|(file, size, _)| (*file, *size)).collect();
    let mut unread = Vec::new();
    for (file, line, size) in census(&root) {
        match entries
            .iter()
            .position(|(listed, listed_size)| *listed == file && *listed_size == size)
        {
            Some(at) => {
                entries.swap_remove(at);
            }
            None => unread.push(format!("(\"{file}\", \"{size}\", \"…\"), // line {line}")),
        }
    }
    assert!(
        unread.is_empty(),
        "review 2498's C7 (ADR 6263): each of these reservations is sized by something other \
         than length arithmetic and is not in `READ` — read where its size comes from, ask the \
         bound before it where the size is a count the file declares, and list it with that \
         reading:\n  {}",
        unread.join("\n  ")
    );
    assert!(
        entries.is_empty(),
        "these `READ` entries answer no site, so what they read is gone — remove them:\n  {}",
        entries
            .iter()
            .map(|(file, size)| format!("{file}: {size}"))
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// Trap 13: the census finds a planted declared reservation, passes length arithmetic, and
/// leaves comments, writers and test code out.
#[test]
fn the_census_finds_a_planted_reservation_and_passes_a_length() {
    let planted = sizes(&code_lines(
        "let n = dict.get(\"N\");\nlet a = Vec::with_capacity(n);\nlet b = vec![0u8; \
         data.len().saturating_mul(2)];\n// Vec::with_capacity(count)\n",
    ));
    assert_eq!(
        planted,
        [
            (2, "n".to_owned()),
            (3, "data.len().saturating_mul(2)".to_owned())
        ]
    );
    assert!(!length_arithmetic("n"));
    assert!(!length_arithmetic("count.min(MAX)"));
    assert!(!length_arithmetic("data.len().saturating_mul(width)"));
    assert!(!length_arithmetic("header.count()"));
    // A length beside a declared count vouches for itself alone (ADR 9785).
    assert!(!length_arithmetic(
        "data.len().saturating_add(declared.max(1))"
    ));
    assert!(!length_arithmetic("row_len.min(data.len())"));
    assert!(!length_arithmetic(
        "lut.samples.len() * usize::from(lut.inputs)"
    ));
    assert!(length_arithmetic("self.pages.entries.len() + pair.0.len()"));
    assert!(length_arithmetic("data.len().saturating_mul(2)"));
    assert!(length_arithmetic("usize::from(table.len()) + 1"));
    assert!(length_arithmetic("MAX_ENTRIES"));
    assert!(length_arithmetic("64"));
    // The code after a test helper near the top of a file is read, and the helper is not.
    assert_eq!(
        sizes(&code_lines(
            "#[cfg(test)]\nfn helper(n: usize) {\n    let _ = vec![0u8; n];\n}\n\
             fn f(m: usize) {\n    let _: Vec<u8> = Vec::with_capacity(m);\n}\n"
        )),
        [(6, "m".to_owned())]
    );
    assert_eq!(repeated_size("[0; 4], 2"), None);
    assert!(outside_the_population("pdf-syntax/src/linearize.rs"));
    assert!(!outside_the_population("pdf-syntax/src/xref.rs"));
}
