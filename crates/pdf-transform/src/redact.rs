//! `redact` — applying a redaction annotation, ISO 32000-2 §12.5.6.23.
//!
//! The owner's `doc/questions/A64`: applying a redaction is in scope. §12.5.6.23's second
//! phase — "remove all content identified by the redaction annotation, as well as the
//! annotation itself … remove all traces of the specified content" — is a *removal*, which is
//! why it is a **write-new-file** operation through RFC 0002's serializer and never §7.5.6's
//! incremental update: an update appends and leaves the producer's bytes in the file byte for
//! byte, and a removal that left the bytes would be no redaction at all (principle 1: a
//! redaction that only covers is a security defect).
//!
//! # What is removed, and how the bytes go
//!
//! Table 195 gives the region: `/QuadPoints` where present, else `/Rect`. "Within the region"
//! is **bounding-box intersection** — the choice §12.5.6.23 leaves open, recorded as a choice
//! (principle 5): centre-in-region leaves legible half-glyphs and containment leaks by
//! construction, so the box that *touches* the region is removed.
//!
//! The page is interpreted **without `/Annots`** — [`crate::render::page_to_draw`] with
//! `annotations` false — because [`pdf_model::content::Interpretation::text_layer`] otherwise
//! carries the §12.5.3 annotation-appearance pass as well as the content, and the removal reads
//! only `/Contents`. Each code the interpreter placed has a quadrilateral in the display
//! list's own space ([`pdf_model::content::base_transform`] maps the region into the same
//! space); a code whose box meets the region is deleted from the content stream. A deleted
//! glyph's advance is restored as a §9.4.3 `TJ` adjustment so the surviving text does not
//! slide, and the adjustment needs **no font metrics**: §9.4.4's `w0` is the placed
//! quadrilateral's own advance vector, read back through the text-rendering matrix the walk
//! tracks. The walk is held to the interpreter by a **code count**: where the two disagree the
//! page is refused rather than cut wrong (trap 13's calibration).
//!
//! **What that adjustment keeps is a trace, and it is kept by choice** (2324-D15, ADR 3964). One
//! `TJ` number restores each removed run, so the run's total width is in the file, and the next
//! kept glyph's position states the same width anyway. A short word such as a name or a number
//! can be narrowed to a few candidates by its width, which is a published attack on redaction.
//! §12.5.6.23 asks for the content's traces to be removed, and it states nothing about the
//! layout of what is kept. This removal keeps the layout: the surviving text stays where its
//! producer put it, and the width is what that choice costs.
//!
//! # Destroying image data (§12.5.6.23)
//!
//! §12.5.6.23: "If a portion of an image is contained in a redaction region, that portion of the
//! image data shall be destroyed; clipping or image masks shall not be used to hide that data."
//! An image `XObject` whose placement meets the region has its **samples overwritten in the
//! source grid**: each sample whose area, placed by the transform into the display list's space, a
//! region covers any part of (ADR 10634) has all of its component bits set to **zero** — the image's
//! own zero in the integer sample domain of §8.9.5.2, which maps through any `/Decode` array to
//! that array's `Dmin` and so carries none of the original sample. The image is then re-encoded
//! with `FlateDecode` and written as a new stream, so the cleared samples are gone from the
//! decoded image rather than covered. Samples outside every region are byte-identical to the
//! original decode. Because clearing an image object modifies bytes every placement of it shares,
//! an image another page also draws is **copied for the redacted page** rather than replaced: the
//! marks that other placement draws are content the annotation did not identify, and the copy is
//! what the redacted page's resources name (ADR 1196).
//!
//! An image behind a **codec** — `DCTDecode` (§7.4.8), `CCITTFaxDecode` (§7.4.6), `JBIG2Decode`
//! (§7.4.7) or `JPXDecode` (§7.4.9) — cannot be zeroed in its packed grid, because its bytes are
//! the codec's input rather than samples. But a codec is a filter, and Table 87 says what it
//! delivers: one-bit samples from the two bilevel filters and eight-bit samples from `DCTDecode`,
//! with `/BitsPerComponent` consistent with them. Those are the image's
//! samples, the integers its `/ColorSpace`, `/Decode`, colour key and a mask's `/Matte` describe,
//! so they are taken from the codec run as a filter ([`pdf_model::image::filter_samples`], under
//! the process's isolation — confined in the program, principle 3), cleared in the grid the
//! dictionary states, and written under `FlateDecode` with the dictionary carried: a lossless,
//! non-codec filter, so the redacted region is exactly zero and cannot round-trip back through
//! the codec that would leak it (ADR 1371). A **`JPXDecode`** image is written as the decoder's
//! own integers, each component at its own depth in the field of the widest, in the colour space
//! §7.4.9 names ([`pdf_model::image::jpx_samples`], ADRs 1333 and 1371). It is decoded at full
//! resolution within the operator's `--image-samples` budget, never at the reduced level a viewer
//! may take.
//!
//! Nothing outside the region is converted, requantised or resampled, so a picture's §8.9.6.4
//! **colour key** is carried with its samples, and a picture pre-blended with §11.6.5.2's
//! **matte** is cleared to the matte, which Table 144's formula gives at the zero opacity the
//! cleared soft mask states, in whatever colour space the picture is in (ADRs 1333, 1371).
//!
//! **A mask is image data too** (ADR 1277). A picture's §11.6.5.2 `/SMask` and §8.9.6.3 `/Mask`
//! streams hold its shape sample by sample, and both lie on the picture's unit square, so each is
//! cleared as an image of its own — on its own grid, under the picture's placement — and the
//! picture names the cleared copy. A codec picture is decoded with its masks set aside, so they
//! are carried rather than multiplied into an alpha the re-encode has no channel for; a
//! `JPXDecode` picture whose `/SMaskInData` puts the opacity inside the codestream has that
//! channel cleared beside its samples and written as the soft-mask image Table 87 says the
//! processor creates from it.
//!
//! An **inline image** (§8.9.7's `BI`\u{2026}`ID`\u{2026}`EI`) has its samples in the content
//! stream itself rather than a referenced object, so destroying them is a **content-stream
//! splice**: the whole run is replaced with a freshly built inline image whose region samples are
//! the same zero constant, re-encoded `FlateDecode`, and every byte of `/Contents` outside the
//! run is left exactly as it was. The replacement carries every §8.9.7 key the source stated
//! (grid, colour space, `/Decode`, `/ImageMask`\u{2026}) with only the encoding replaced, a colour
//! space resource under the name the producer gave it; one behind `DCTDecode` or
//! `CCITTFaxDecode` carries the samples its filter delivers, as an image `XObject` behind them
//! does.
//!
//! # Every font's codes, and where a Type 3 glyph marks (ADR 1351)
//!
//! The code is the unit of removal, so a string is split exactly where a reader splits it: one
//! byte for a simple font, and for a composite font as many bytes as §9.7.6.2's codespace ranges
//! extract for each code, through the `CMap` the font loader resolves
//! ([`pdf_font::composite_cmap`]) and the function it decodes with. A Type 3 glyph is a content
//! stream that may mark past its advance, so its code is tested against the box its description
//! declares — `d1`'s, or the font's `/FontBBox` for a `d0` glyph, or where that box is all zero
//! the box its own marks fill when the description is run (`type3`, ADR 1363) — carried to the
//! page by `/FontMatrix` and §9.4.4's text rendering matrix. The glyph description itself is the
//! font's and stays; only the code that invoked it goes, and its advance is restored like any
//! other — in writing mode 1 by §9.4.4's `ty`, from the descendant's `/W2` and `/DW2`.
//!
//! # `sh`, soft-mask groups and a stroke's own state (ADRs 1351, 1352)
//!
//! `sh` paints the clip, so where it meets the region the clip is cut: the shading is painted
//! through the clip intersected with the region's complement (`shading`). A soft mask's group
//! is content that marks the page as shape or opacity, so it is entered at the `gs` that
//! establishes it and cut like any other stream. A stroke's surviving outline is filled in the
//! stroke's own colour, alpha and overprint — stated by a graphics state dictionary the stream's
//! resources gain where the fill's differ.
//!
//! # Located shading data, a hairline and an object drawn twice (ADRs 1363, 10450)
//!
//! A shading's data located in the region alone — a mesh's vertices and corners, a radial
//! shading's inner circles, a function-based shading's samples — are destroyed where they are
//! stated, and the shading is written afresh for the page (`located`, `mesh`); an axial
//! shading's values lie on lines that leave any region, so it is cut by its clip alone. A stroke
//! of width 0 is cut along its path rather than as an outline, since §8.4.3.2 states its width in
//! device pixels. An image, a form or a shading drawn more than once is cut at each placement for
//! what the region covers there: a copy per edit asked for, each named where it is drawn, and the
//! producer's object kept only for a placement the region missed (`placements`). A page is walked
//! until those copies are settled.
//!
//! # An outline that clips, and the places of what went (ADRs 11181, 11182)
//!
//! A shape filled through a clip is told by the clip, so an outline that clips is cut as a fill is,
//! and a rectangle stands. The operators that placed the marks taken — `cm`, `Td`, `Tm`, a clip —
//! go where nothing that is left rests on them (`positions`).
//!
//! # What is refused, never cut wrong (trap 5)
//!
//! A page is refused by name — its content and its `/Redact` annotations left as the file
//! wrote them — where removal cannot be proven to leave no trace, and every refusal is an owed
//! capability or a reading of the clause rather than a silence:
//!
//! - any **code count** the interpreter does not confirm;
//! - a **Type 3 glyph** whose description the interpreter could not draw in full, where its marks
//!   are measured rather than declared;
//! - a **composite font** whose `CMap` does not resolve;
//! - **text shown in a clipping mode** (§9.3.6, `Tr` 4 to 7) that meets the region, since its
//!   removal changes the clipping path its `ET` sets (ADR 9424) — in any font but a Type 3 one,
//!   whose text adds nothing to it (ADR 10453);
//! - a **calculator function** (§7.10.5) of two inputs under a region whose `/Range` states no
//!   constant, whose program is not one procedure, or whose guard would pass the reader's budget
//!   (ADR 7358), a one-input one whose `/Domain` or `/Range` states no stitching over it or whose
//!   region-only spans outnumber the bound on a stitching function's pieces, and a **shading**
//!   whose data meeting the region do not read — a mesh stream or a sample table that does not
//!   decode as its clause states;
//! - a **codec image whose decode is not its own grid** — a `JPXDecode` codestream larger than
//!   the operator's budget, which is refused rather than decoded at a reduced resolution level
//!   (§7.4.9 NOTE 3) that would resample the image outside the region too, and a filter that
//!   stopped short of the grid — or whose samples no image this removal writes can hold: a
//!   `JPXDecode` component deeper than Table 87's sixteen bits;
//! - a **codec image whose dictionary contradicts its filter's output** — components its colour
//!   space does not take, an image mask whose samples are not one bit, a grid the codestream does
//!   not state — which has no one image to carry;
//! - an **inline image** behind a filter §8.9.7 forbids inline, or whose colour space holds a
//!   reference no resource name in force reaches;
//! - a **painted path** whose marks the cut cannot take exactly: one whose path object another
//!   operator interrupted, and one whose surviving coordinates are too large for
//!   `paths::Cut::margin_holds` to prove the cut edge cannot round into the region;
//! - a **form `XObject`** (§8.10) whose content does not decode, one that draws itself, one the
//!   page's resources name directly rather than by reference, so no object can be replaced, and
//!   a page asking for more copies of its forms, its images or its shadings than
//!   `forms::MAX_COPIES`, or not settled in `placements::MAX_WALKS` walks;
//! - a **tiling pattern's cell** (§8.7.3.1) that would have to name a copy, since no cell's stream
//!   is rewritten.
//!
//! An encrypted document is refused outright where no protection is stated for the output,
//! because the redaction would otherwise be written in the clear (ADR 1162).
//!
//! # Cutting a painted path (§8.5, §12.5.6.23)
//!
//! A glyph's unit of removal is its code and an image's is its sample; a painted path has neither,
//! so its removal is **geometric**. The path's subpaths are cut to the complement of the region
//! and the surviving geometry is written back as fresh §8.5.2 construction operators, so the
//! coordinates that described the removed marks are gone from the file — a clip would have left
//! them, which is the failure the clause names for an image when it forbids a mask. A path wholly
//! inside the region loses its painting operator with its geometry; one clear of the region keeps
//! its own bytes. `paths` is the construction, its exactness argument, and the margin that makes
//! the rounding at the cut edge a proof rather than a hope. ADR 1195.
//!
//! # Entering a form (§8.10)
//!
//! A form `XObject` is "a self-contained description of any sequence of graphics objects", so the
//! marks it draws under the region are described in *its* stream and the walk enters it — always,
//! not only when it meets the region, because the interpreter runs a form's content inline and the
//! placed-code count this walk is calibrated against therefore includes the form's codes. §8.10.1's
//! step b) puts the form's `/Matrix` in front of the transform at the `Do`, and Table 93's
//! `/Resources` is what its names resolve in, the page's where it states none (ADR 0255).
//!
//! A form §8.11 hides — by its own `/OC`, or by the marked-content sequence it is invoked in — is
//! entered too: a layer is a reader's setting, and the hidden form's codes are still in the file.
//! The interpreter, which may skip such a form (§8.11.3.1), is asked to enter it hidden instead
//! ([`pdf_model::view::ViewState::enter_hidden_forms`]), so its codes are counted as a hidden
//! section's are (2324-D14, ADR 9423).
//!
//! # A shared object is copied, never replaced (ADR 1196)
//!
//! An object drawn on the redacted page **and** somewhere else carries marks the annotation did
//! not identify, so destroying them would remove content nobody asked for. The removal is written
//! into a copy the redacted page's own `/Resources` names; the original stays exactly as the
//! producer wrote it. Everything on the path to that copy — the `/XObject` subdictionary, a
//! nested form's `/Resources` — is copied with it, and everything that reaches nothing replaced is
//! still shared.
//!
//! # The overlay, after the removal (ADR 2868)
//!
//! Table 195's `/RO`, `/IC` and `/OverlayText` describe the mark drawn *over* the region after
//! the removal. `/RO` is a form the producer wrote, and it is drawn — appended to the edited
//! content, so strictly after the removal and never in its place — with its origin on the
//! annotation rectangle's lower-left corner (`overlay`, `doc/questions/A842`). `/IC`'s fill and
//! `/OverlayText` would be marks this program composes, the far side of `CLAUDE.md`'s authoring
//! line, so where no `/RO` makes the table ignore them they are not drawn, and that is reported
//! as a per-page [`crate::Departure`] from §12.5.6.23's full application semantics. A person at a
//! window may ask for the fill ([`BlackOutPlan`], ADR 11450).
//!
//! # What else stops describing the content (§14.5, §12.3.4, ADR 3717)
//!
//! A redacted page's content is not the content its other entries were written for, and three of
//! them would go on asserting otherwise. Its `/PieceInfo` holds a producer's private data — "all
//! of the private data needed by the PDF processor other than the actual content of the
//! document, page, or form" (§14.5), an editor's own copy of the artwork as often as not — and
//! §14.5 makes the page's `/LastModified` the test of whether that data is current:
//!
//! > If the page-piece dictionary contains several data dictionaries, their modification dates
//! > can be compared with those in the corresponding entry of the page object or form dictionary
//! > \[…], or the ModDate entry of the document information dictionary \[…], to ascertain
//! > whether the data dictionary corresponds to the current content of the document, page or
//! > form.
//!
//! Carried unchanged, the two dates still compare equal, so the private data is declared current
//! after its content was removed. This program has no clock to write a new date with (RFC 0002
//! section 9), so the remedy is to stop asserting the old one: a redacted page and an edited form
//! are written without `/PieceInfo` and `/LastModified` (Table 31 and Table 93 require the date
//! only beside the dictionary), and a redacted page without its §12.3.4 `/Thumb`, a picture of the
//! page before the removal. Where any page was redacted, the document's content changed too, and
//! the catalog's `/PieceInfo` goes the same way; the information dictionary's `/ModDate` is
//! carried as the source stated it, with nothing left to compare it against. §12.5.6.23 asks
//! this of the removal in any case — a processor "shall remove all traces of the specified
//! content" and "shall also be diligent in their consideration of all content that can exist in a
//! PDF document" — and each entry dropped is a [`crate::Departure`] in the redaction's report,
//! never a silent change. A redacted page's and an edited form's own §14.3.2 `/Metadata` packet
//! goes with them: it describes the content the removal changed (ADR 3725).
//!
//! # Every other place the region's content is copied (ADR 3725)
//!
//! What the region held can be repeated outside the content stream, and §12.5.6.23's "all traces"
//! reaches the places that describe or draw *it*: a marked-content property list's and a
//! structure element's `/ActualText`, `/Alt` and `/E` (`marked`, `traces`), an annotation whose
//! rectangle meets the region and the field value its widget showed, and a popup that would carry
//! a removed annotation back. Each is removed or restated and reported. A copy of the same words
//! in an outline, a name, an embedded file or the document's metadata is not in the region; it is
//! looked for and named in a [`crate::Warning`], and redacting it there is the reader's choice.
//! `crates/pdf-transform/tests/redaction_leaves_no_trace.rs` proves both halves by extraction.
//!
//! # Where each concern lives (ADR 2032)
//!
//! This file keeps the state the walk carries (`Walk` and the types it holds), the entry points
//! (`run` and the operator dispatch) and the page-level planning and writing. One module per
//! concern holds an `impl Walk` for it: `text` (codes and the showing operators), `painting`
//! (path construction and the cut), `frames` (`Do`, forms and the frame a stream runs in),
//! `images` (the plans that clear an image's samples), `inline` (the inline image splice),
//! `graphics_state` (`gs` and soft masks), `regions` (the region in the stream's space) and
//! `marked` (marked-content sequences the removal reaches) and `tiling` (a tiling pattern's cell
//! under the region, ADR 3946); `forms`, `located`, `mesh`, `paths`, `shading` and `type3` are the
//! constructions those concerns call, `overlay` draws Table 195's `/RO` once they are done,
//! `placements` decides which placement is written from which copy, `kept` finds what of the marked
//! content the written file still holds and names it (ADR 10538), `named` says which references keep
//! a stream in it (ADR 10635), `stated` reads a dictionary's
//! numbers as the page does, `traces` finds what else in the file describes the region, and
//! `verify` reads the written file back before anything is reported (ADR 3945).

mod account;
mod annotations;
mod certain;
mod deep;
mod forms;
mod frames;
mod graphics_state;
mod images;
mod inline;
mod kept;
mod located;
mod marked;
mod mesh;
mod named;
mod overlay;
mod painting;
mod parent_tree;
mod paths;
mod paths_again;
mod placements;
mod positions;
mod proxies;
mod regions;
mod selected;
mod shading;
mod spelled;
mod split;
mod stated;
mod straight;
mod text;
mod tiling;
mod traces;
mod type3;
mod undrawn;
mod unread;
mod verify;
mod viewports;
mod words;
mod xfa;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Arc;

use pdf_model::colour::ColourSpace;
use pdf_model::content::{Interpretation, base_transform};
use pdf_model::image::ORDINARY_JPX_SAMPLES;
use pdf_model::pdfua;
use pdf_model::{Page, Pages};
use pdf_render::Transform;
use pdf_render::geom::Point;
use pdf_syntax::Document;
use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Assembly, Form, Options, Unsigning, flate_encode};

use crate::optimize::{
    catalog_of, copy_closure, refuse_a_source_a_copy_would_carry_broken, report_unsigning,
};
use crate::pattern::{Fill, Pattern};
use crate::{Declined, Departure, Origin, Output, Protect, Refusal, Report, Sinks, Warning};
use split::Split;

pub use account::{Account, Obstacle, Still, Taken, Where};

/// The deepest a reference chain is followed when carrying a replaced page's entries.
const MAX_DEPTH: usize = 64;

/// The entries of a redacted page that describe the content before the removal, dropped from
/// the written page (§14.5's `/PieceInfo` and Table 31's `/LastModified` that dates it, and
/// §12.3.4's `/Thumb`, ADR 3717; §14.3.2's own `/Metadata` packet, which describes the page's
/// content and may quote it, ADR 3725).
const STALE_PAGE_ENTRIES: [&[u8]; 4] = [b"PieceInfo", b"LastModified", b"Thumb", b"Metadata"];

/// The entries of an edited form `XObject` that describe its content before the removal:
/// §14.5's `/PieceInfo` and Table 93's `/LastModified` (ADR 3717), its §14.3.2 `/Metadata`
/// packet (ADR 3725), and §14.13.7's `/AF`, the files the producer associated with it, which may
/// be the data or the drawing its marks were made from (ADR 9665), and Table 93's `/PtData`,
/// §12.10.5's extended data attached to points of the form, those under the region among them
/// (ADR 10683).
const STALE_FORM_ENTRIES: [&[u8]; 5] =
    [b"PieceInfo", b"LastModified", b"Metadata", b"AF", b"PtData"];

/// The entries by which a form stands in for something that another file holds: §8.10.4's `/Ref` and
/// §14.11.7's `/OPI` ([`proxies`], ADR 10678).
const PROXY_ENTRIES: [&[u8]; 2] = [b"Ref", b"OPI"];

/// The entries of an image `XObject` whose samples the removal destroyed that describe the
/// samples before it: its §14.3.2 `/Metadata` packet, which may hold a thumbnail of the picture
/// and words about it, §14.11.7's `/OPI`, a proxy's link to the original it stands for
/// (2324-D05, ADR 3948), and Table 87's `/PtData`, §12.10.5's extended data attached to points of
/// the picture, those under the region among them (2387-Y18). Table 87's `/Measure` is kept: its
/// scale and units describe the image's coordinates, which the removal does not move, not its
/// samples. §14.13.7's `/AF` goes too: the files the producer associated with the image, its source
/// picture among what they may be (ADR 9665), and so does §14.5's `/PieceInfo`, in which a program
/// may keep the picture it was made from.
const STALE_IMAGE_ENTRIES: [&[u8]; 5] = [b"Metadata", b"OPI", b"PtData", b"AF", b"PieceInfo"];

/// One document's `/Redact` annotations applied, and the result written as a new file.
#[derive(Debug, Clone, PartialEq)]
pub struct RedactPlan {
    /// Which source.
    pub source: usize,
    /// How the output is named.
    pub names: Pattern,
    /// The most samples — pixels times channels — a `JPXDecode` image may be decoded to at full
    /// resolution, where the operator states more than the viewer's own budget
    /// (`pdf_model::image::ORDINARY_JPX_SAMPLES`); `None` for that budget.
    ///
    /// A viewer may draw a codestream over its budget at a reduced resolution level (§7.4.9
    /// NOTE 3), and a redaction cannot, because it writes the image back: a reduced grid would
    /// resample every sample outside the region. So the redaction decodes at full resolution or
    /// refuses by name, and how much memory and time that may take is a decision about the
    /// machine the verb runs on, which is its operator's (`--image-samples`, ADR 1333).
    pub image_samples: Option<u64>,
    /// What is written when the walk refuses a page: by default nothing at all (A1188, ADR 3961).
    pub on_refusal: OnRefusal,
}

/// The marks of a document carried out for the person who set them at a window: [`RedactPlan`], with the
/// colour of each mark painted over its emptied place, and the finished file read again for the words
/// that went ([`Account`], in [`Report::redaction`]). ADRs 11450 and 11452.
#[derive(Debug, Clone, PartialEq)]
pub struct BlackOutPlan {
    /// What is taken out, and how the new file is named.
    pub redaction: RedactPlan,
}

/// What a redaction writes when its walk refuses a page — when removal from that page cannot be
/// shown to leave no trace, so its content would stand in the file under an unapplied `/Redact`
/// cover.
///
/// §12.5.6.23 requires a processor applying a redaction to "remove all traces of the specified
/// content", and the owner's `doc/questions/A834` reads that as removal, never cover. A file that
/// holds one page's covered content as the producer wrote it is not a redacted copy, so by
/// default it is not written: the owner's `doc/questions/A1188`. ADR 3961.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnRefusal {
    /// No output reaches the sink. The report names each refused page and why, and one more
    /// refusal names the output that was not written.
    #[default]
    WriteNothing,
    /// The pages the walk could redact are redacted, and each refused page is written as the
    /// file had it, its `/Redact` annotations still in place. The caller asked for this
    /// deliberately. The output's name carries [`PARTIAL_MARK`] before its extension, and a
    /// warning in the report lists the pages whose covers were not applied, so the file
    /// cannot pass as a redacted copy.
    WritePartial,
}

/// What a partial redaction's output name carries before its extension (`out.pdf` becomes
/// `out.NOT-FULLY-REDACTED.pdf`), so that the name alone tells a reader the file is not a
/// redacted copy (A1188, ADR 3961).
pub const PARTIAL_MARK: &str = "NOT-FULLY-REDACTED";

/// `name` with [`PARTIAL_MARK`] put before the extension of its last path component, or after
/// it where that component has none: the name a partial redaction's output takes in place of
/// `name` (A1188, ADR 3961). A broker that admits a confined worker's outputs by the `-o` pattern
/// admits this one too where the partial output was asked for.
#[must_use]
pub fn partially_redacted_name(name: &str) -> String {
    let file = name.rfind(['/', '\\']).map_or(0, |at| at.saturating_add(1));
    match name.get(file..).and_then(|last| last.rfind('.')) {
        Some(dot) if dot > 0 => {
            let at = file.saturating_add(dot);
            let (stem, extension) = name.split_at(at);
            format!("{stem}.{PARTIAL_MARK}{extension}")
        }
        _ => format!("{name}.{PARTIAL_MARK}"),
    }
}

/// Applies every `/Redact` annotation this document states and writes the redacted document.
///
/// `at` is the document's position among the opened ones — one, for this verb. `black_out` is
/// [`BlackOutPlan`]'s.
///
/// # Errors
///
/// [`Refusal::NoSuchSource`], [`Refusal::Reconstructed`] where the document's structure is only
/// this reader's recovery, [`Refusal::Assembly`] where the document is encrypted or cannot be
/// rewritten, and [`Refusal::Sink`] where the output cannot be written.
#[expect(
    clippy::too_many_lines,
    reason = "one ordered application: plan each page, remove, overlay, write, then report"
)]
pub(crate) fn run(
    (plan, form_entries, black_out): (&RedactPlan, Option<u64>, bool),
    at: usize,
    documents: &[Document],
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    report: &mut Report,
) -> Result<(), Refusal> {
    let said_before = report.warnings.len();
    let refused_before = report.refused.len();
    let mut account = black_out.then(Account::default);
    let ceilings = Ceilings {
        image_samples: plan.image_samples.unwrap_or(ORDINARY_JPX_SAMPLES),
        form_entries,
    };
    let document = documents.get(at).ok_or(Refusal::NoSuchSource {
        at: plan.source,
        count: documents.len(),
    })?;
    let root = catalog_of(document)?;
    refuse_a_source_a_copy_would_carry_broken(document, root)?;
    // A file a person has blacked out from the window is one they send, so no box in it looks signed
    // (ADR 11519); a producer's `/Redact` applied from the command line keeps the field, as every
    // rewriting verb does (ADR 3969).
    let signed = document;
    let bare = black_out.then(|| {
        crate::unsigned::without(
            crate::clean::with(document, crate::clean::Changed::new()),
            root,
        )
    });
    let document = bare.as_ref().unwrap_or(document); // not a repair: the document as it is.
    if document.is_encrypted() && protect.is_none() {
        // §12.5.6.23 requires a redaction to "remove all traces of the specified content", and a
        // person who put a password on a document meant its contents not to be read. Writing the
        // survivors into a file with no `/Encrypt` would answer the first requirement by
        // breaking the second, and it would do so silently — every remaining page of a
        // protected document in the clear. So a source the caller stated no protection for is
        // refused rather than downgraded; supplying one, through `apply_protected`, writes a
        // redaction protected by §7.6.4's handler instead. ADR 1162.
        return Err(Refusal::Assembly(
            "§7.6: this document is encrypted and no passwords were supplied to encrypt the \
             redaction with, so it is refused rather than written unprotected"
                .to_owned(),
        ));
    }

    let straight = straight::straightened(document);
    let document = straight.as_ref().unwrap_or(document);
    let root = document.place_of(root).0;

    // The single-referrer guard on image clearing (see `owns`) reads how many
    // times each object is referenced across the whole document. It is counted once here rather
    // than per placement; `redact` is an offline verb, so the one walk of every in-use object is
    // affordable where it would not be on the launch path.
    let counts = named::reference_counts(document);

    let pages = Pages::new(document);
    let mut applied: Vec<AppliedPage> = Vec::new();
    let mut cleared_images = 0usize;
    let mut annotations = 0usize;
    let mut glyphs = 0usize;
    let mut inline_images = 0usize;
    let mut cut_paths = 0usize;
    let mut departures: Vec<(usize, String)> = Vec::new();
    let mut invalidated: Vec<(Option<usize>, String)> = Vec::new();
    let mut removals: Vec<(Option<usize>, String)> = Vec::new();
    let mut checks: Vec<verify::Check> = Vec::new();
    let mut image_entries: Vec<(usize, String)> = Vec::new();
    let mut refused_pages: Vec<usize> = Vec::new();
    let mut sources = proxies::Sources::default();
    let catalog = document.get(root);

    for index in 0..pages.len() {
        let Some(page) = pages.get(index) else {
            continue;
        };
        // A `/Redact` whose region cannot be read asks for content this verb cannot find, so its
        // page is refused by name; passing it over would write the content without the annotation
        // that asked for it to go (ADR 9664).
        let regions = match redactions(document, &page, black_out) {
            Ok(regions) => regions,
            Err(why) => {
                refused_pages.push(index.saturating_add(1));
                report.refused.push(Declined {
                    source: plan.source,
                    page: Some(index.saturating_add(1)),
                    subject: "§12.5.6.23 redaction".to_owned(),
                    detail: why,
                });
                continue;
            }
        };
        if regions.is_empty() {
            continue;
        }
        // A page stated directly in its parent's `/Kids` has no object number, and the removal
        // writes a redacted page by replacing its object (ADR 1196). Table 30 makes each kid "an
        // indirect reference", so such a page is refused by name, under A1188's default of
        // writing nothing, rather than passed over with its region's content intact (ADR 4035).
        // The object that holds the page is the one written again, whatever chain /Kids names it by.
        let Some(page_id) = page.id.map(|id| document.place_of(id).0) else {
            refused_pages.push(index.saturating_add(1));
            report.refused.push(Declined {
                source: plan.source,
                page: Some(index.saturating_add(1)),
                subject: "§12.5.6.23 redaction".to_owned(),
                detail: "§7.7.3.2: this page is a direct object in its parent's /Kids, where \
                         Table 30 states an indirect reference, so no object number names it \
                         for the redacted page to replace; its /Redact annotations were not \
                         applied"
                    .to_owned(),
            });
            continue;
        };
        match plan_page(document, &page, &regions, (&counts, ceilings)) {
            Ok(edit) => {
                // §12.5.6.23: destroy the image data. Grouped and cleared per page, so a shared
                // image's destroyed samples belong to this page's copy alone.
                let images = clear_images(document, edit.clears)?;
                let length = page.content(document).len();
                let parts = kept::parts(document, &page, (length, &edit.edits));
                annotations = annotations.saturating_add(regions.len());
                glyphs = glyphs.saturating_add(edit.removed);
                inline_images = inline_images.saturating_add(edit.inline_images);
                cut_paths = cut_paths.saturating_add(edit.paths);
                let pictures = images.iter().filter(|image| {
                    // A mask of fewer samples may lose one where the picture loses none.
                    image.role == Role::Picture && image.is_touched
                });
                let pictures: HashSet<ObjectId> = pictures.map(|image| image.id).collect();
                cleared_images = cleared_images.saturating_add(pictures.len());
                // Table 195's `/RO`, strictly after the removal: `edit.content` is the page with
                // the region's content already gone, and the forms are drawn over it.
                let stated = regions.iter().map(|region| &region.overlay);
                let after = overlay::after_removal(document, &page.resources, edit.content, stated);
                checks.push(verify::Check {
                    index,
                    boxes: regions
                        .iter()
                        .flat_map(|region| region.boxes.iter().copied())
                        .collect(),
                    removed_end: after.removed_end,
                });
                departures.extend(after.departure.map(|why| (index.saturating_add(1), why)));
                invalidated.extend(
                    stale_entries(document, &page.dict, &edit.forms)
                        .map(|what| (Some(index.saturating_add(1)), what)),
                );
                image_entries.extend(
                    stale_image_entries(document, &images)
                        .into_iter()
                        .map(|what| (index.saturating_add(1), what)),
                );
                departures.extend(
                    raised_images(&images)
                        .into_iter()
                        .chain(raw_codestream_images(&images))
                        .map(|why| (index.saturating_add(1), why)),
                );
                let removed = removed_with(
                    document,
                    (&page, ceilings.form_entries),
                    &regions,
                    index,
                    &mut removals,
                );
                let at = index.saturating_add(1);
                removals.extend(proxy_entries(document, &edit.forms).map(|what| (Some(at), what)));
                if let Some(account) = &mut account {
                    account.taken.push(Taken {
                        page: at,
                        places: regions.len(),
                        letters: edit.removed,
                        pictures: pictures.len().saturating_add(edit.inline_images),
                        drawings: edit.paths,
                        notes: removed.others.saturating_add(removed.direct.len()),
                    });
                }
                if let Some(catalog) = catalog.as_dict() {
                    sources.add(document, catalog, (&page.dict, at));
                }
                let boxes: Vec<[f32; 4]> = regions
                    .iter()
                    .flat_map(|region| region.boxes.iter().copied())
                    .collect();
                let viewports = viewports::restated(document, &page.dict, &boxes);
                if let Some(restated) = &viewports {
                    removals.push((
                        Some(at),
                        format!(
                            "the /PtData of {} viewport(s) that meet the region not written; which \
                             of its points the region covers is not known (§12.10.5)",
                            restated.count
                        ),
                    ));
                }
                if edit.names.left.is_spilled() {
                    report.warnings.push(Warning {
                        source: plan.source,
                        page: Some(at),
                        detail: "§12.5.6.23 and §8.9.5: a picture on this page lost more than was \
                                 marked. Its samples are large, one sample is one value, and it \
                                 could not be written with samples as small as the mark needs"
                            .to_owned(),
                    });
                }
                if edit.names.left.is_less_smooth() {
                    report.warnings.push(Warning {
                        source: plan.source,
                        page: Some(at),
                        detail:
                            "§8.9.5.3: a picture on this page asks to be drawn smoothed. It was \
                                 written with more and smaller samples, so that no more than the \
                                 mark goes, and it may look less smooth, also away from the mark"
                                .to_owned(),
                    });
                }
                if removed.undrawn > 0 {
                    report.warnings.push(Warning {
                        source: plan.source,
                        page: Some(index.saturating_add(1)),
                        detail: format!(
                            "§12.5.6.23: {} annotation(s) clear of every region by their /Rect \
                             could not be drawn whole, so whether what is missing lies in one was \
                             not judged",
                            removed.undrawn
                        ),
                    });
                }
                let stripped = fonts_only_the_region_used(
                    document,
                    &page.dict,
                    &edit.fonts_only_in_region,
                    &counts,
                );
                if !stripped.is_empty() {
                    removals.push((Some(index.saturating_add(1)), stripped_phrase(&stripped)));
                }
                // 2387-Y14: a font only the region used that could not be written without its
                // program — held where other content may draw it, or a Type 3 font whose glyph
                // procedures are the page's marks — is named rather than passed as clean.
                let kept: Vec<ObjectId> = edit
                    .fonts_only_in_region
                    .iter()
                    // Descriptions of a Type 3 font's glyphs have a line of their own ([`kept`]).
                    .filter(|id| !stripped.contains(id) && !edit.names.left.holds_glyphs_of(**id))
                    .filter(|id| {
                        document.get(**id).as_dict().is_some_and(|font| {
                            describes_its_glyphs(document, font) || is_type3(document, font)
                        })
                    })
                    .copied()
                    .collect();
                if !kept.is_empty() {
                    report.warnings.push(Warning {
                        source: plan.source,
                        page: Some(index.saturating_add(1)),
                        detail: kept_fonts_phrase(&kept),
                    });
                }
                if edit.removed > 0 && edit.runs.is_empty() {
                    // 2324-D08: the search for copies elsewhere reads the removed codes as text,
                    // and where they read as none it has nothing to look for, which is said
                    // rather than reported as a search that found nothing.
                    report.warnings.push(Warning {
                        source: plan.source,
                        page: Some(index.saturating_add(1)),
                        detail: format!(
                            "§12.5.6.23: the {} code(s) removed read back as no words, so the rest \
                             of the file could not be searched for copies of them",
                            edit.removed
                        ),
                    });
                }
                let page_files = page.dict.get("AF").filter(|value| **value != Object::Null);
                let kept_files = page_files
                    .map(|value| {
                        let names = traces::file_names(document, value);
                        format!(
                            "the page, part of which the removal took, names {names} in its /AF"
                        )
                    })
                    .into_iter()
                    .chain(edit.associated);
                for kept in kept_files {
                    report.warnings.push(Warning {
                        source: plan.source,
                        page: Some(index.saturating_add(1)),
                        detail: kept_files_phrase(&kept),
                    });
                }
                if edit.unshown > 0 {
                    removals.push((
                        Some(at),
                        format!(
                            "{} comment(s) and string(s) in the content that no operator shows not \
                             written (§7.2.4, §7.8.2)",
                            edit.unshown
                        ),
                    ));
                }
                if edit.described > 0 {
                    removals.push((Some(index.saturating_add(1)), described(edit.described)));
                }
                applied.push(AppliedPage {
                    number: index.saturating_add(1),
                    removed,
                    reached: edit.reached,
                    runs: edit.runs,
                    page_id,
                    placed: page_id,
                    content: after.content,
                    overlays: after.named,
                    resources: (*page.resources).clone(),
                    images,
                    forms: edit.forms,
                    states: edit.states,
                    names: edit.names,
                    parts,
                    located_in_place: Vec::new(),
                    direct_in_place: Vec::new(),
                    stripped_fonts: stripped,
                    viewports,
                });
            }
            Err(skip) => {
                refused_pages.push(index.saturating_add(1));
                report.refused.push(Declined {
                    source: plan.source,
                    page: Some(index.saturating_add(1)),
                    subject: "§12.5.6.23 redaction".to_owned(),
                    detail: skip,
                });
            }
        }
    }

    if let Some(account) = &mut account {
        for declined in report.refused.iter().skip(refused_before) {
            if let Some(page) = declined.page {
                account.refused(page, &declined.detail);
            }
        }
    }

    // A1188: a refused page's content would be written as the producer wrote it, under a
    // `/Redact` annotation that was not applied, so by default the output is not written at all.
    if !refused_pages.is_empty() && plan.on_refusal == OnRefusal::WriteNothing {
        report.refused.push(Declined {
            source: plan.source,
            page: None,
            subject: "§12.5.6.23 redaction output".to_owned(),
            detail: format!(
                "no file was written: the redaction of page(s) {} was refused, and a file \
                 holding their content under an unapplied /Redact cover is not a redacted copy; \
                 a partial output is written only where one is asked for (--partial-output)",
                page_list(&refused_pages)
            ),
        });
        report.redaction = account.map(|account| Account {
            // Nothing went: the file that would lack it was not written.
            taken: Vec::new(),
            ..account
        });
        return Ok(());
    }

    // §12.5.6.23's destroyed images are the image XObjects cleared as new streams and the inline
    // images spliced in the content stream — both had their region samples set to the constant.
    let images = cleared_images.saturating_add(inline_images);

    // A copy whose original no page and no appearance still draws takes the original's place,
    // so the producer's covered marks are not left in the file for pages that only inherit the
    // name (ADR 3861).
    let uses = undrawn::adopt(document, &mut applied, &counts);
    let is_redacted = |number: usize| applied.iter().any(|page| page.number == number);
    let sources = sources.said(document, &is_redacted);
    let unsigning = Unsigning::of(signed);
    let mut written = write_document(
        (document, root),
        &mut applied,
        (&counts, &uses),
        (plan, ceilings, &checks, !refused_pages.is_empty()),
        (&unsigning, &mut account),
        sinks,
        protect,
    )?;
    report.redaction = account;
    if black_out {
        let gone = crate::unsigned::warnings(&unsigning, plan.source, "the new file");
        report.warnings.extend(gone);
    } else {
        report_unsigning(document, root, &unsigning, plan.source, report);
    }
    // What was marked and stays is said before every other note, the heaviest first: a partial
    // output, the objects that hold it, the places its words are repeated in, and what has its shape
    // alone (ADR 10538).
    let mut stays: Vec<Warning> = Vec::new();
    if !refused_pages.is_empty() {
        stays.push(Warning {
            source: plan.source,
            page: None,
            detail: format!(
                "§12.5.6.23: {} is NOT a redacted copy: the /Redact annotations of page(s) {} \
                 were not applied, and those pages are written as the source had them, their \
                 covered content intact; it was written only because a partial output was asked \
                 for",
                written.name,
                page_list(&refused_pages)
            ),
        });
    }
    let kept::Said { objects, shapes } = std::mem::take(&mut written.stays);
    let warning = |(page, detail)| Warning {
        source: plan.source,
        page,
        detail,
    };
    stays.extend(objects.into_iter().map(warning));
    stays.extend(sources.into_iter().map(warning));
    stays.extend(written.beside.into_iter().map(|line| warning((None, line))));
    if written.dangling {
        report.warnings.push(Warning {
            source: plan.source,
            page: None,
            detail: "§7.3.10: a reference named an object this document does not hold and was \
                     written as null"
                .to_owned(),
        });
    }
    report.settled(plan.source, &written.name, written.settlement);
    report.outputs.push(Output {
        name: written.name,
        bytes: written.bytes,
        sanitised: written.sanitised,
        origin: Origin::Redacted {
            source: plan.source,
            pages: pages.len(),
            annotations,
            glyphs,
            images,
            paths: cut_paths,
        },
    });
    let catalog = written.catalog_pieces;
    report_departures(report, plan.source, departures, invalidated, catalog);
    for (page, what) in image_entries {
        report.departures.push(Departure {
            source: plan.source,
            page: Some(page),
            detail: format!(
                "§14.3.2 and §12.5.6.23: {what} not written; each described the samples the \
                 removal destroyed"
            ),
        });
    }
    for kept in &written.associated {
        report.warnings.push(Warning {
            source: plan.source,
            page: None,
            detail: kept_files_phrase(kept),
        });
    }
    removals.extend(written.restated.into_iter().map(|detail| (None, detail)));
    report_removals(report, plan.source, removals);
    stays.extend(repeated_elsewhere(
        plan.source,
        (written.survivors, written.unnamed, written.payloads),
    ));
    stays.extend(unsearched_line(&written.unsearched).map(|line| warning((None, line))));
    stays.extend(shapes.into_iter().map(warning));
    report.warnings.splice(said_before..said_before, stays);
    if pictures_a_page_in_xmp(document, root) {
        // 2324-D06: the search elsewhere reads words, and a thumbnail is a picture, so a page
        // drawn in the document's own XMP is named rather than passed as clean (ADR 3725).
        report.warnings.push(Warning {
            source: plan.source,
            page: None,
            detail: "§12.5.6.23 and §14.3.2: the document's XMP metadata holds a thumbnail \
                     (xmp:Thumbnails), which may picture a page as it was before the removal; it \
                     was written as the producer wrote it"
                .to_owned(),
        });
    }
    Ok(())
}

/// Whether the catalog's §14.3.2 metadata packet holds an XMP thumbnail: the `xmp:Thumbnails`
/// property, whose `xmpGImg:image` is a picture of a page.
fn pictures_a_page_in_xmp(document: &Document, root: ObjectId) -> bool {
    let catalog = document.value_of(root);
    let Some(catalog) = catalog.as_dict() else {
        return false;
    };
    let metadata = document.get_key(catalog, "Metadata");
    metadata
        .as_stream()
        .and_then(|stream| document.decoded_stream_data(stream))
        .is_some_and(|packet| {
            packet
                .windows(b"Thumbnails".len())
                .any(|window| window == b"Thumbnails")
        })
}

/// Page numbers as the report writes them: `3, 7, 12`.
fn page_list(pages: &[usize]) -> String {
    pages
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The redaction's report of what else the removal took (`traces`, ADR 3725).
fn report_removals(report: &mut Report, source: usize, removals: Vec<(Option<usize>, String)>) {
    for (page, detail) in removals {
        report.departures.push(Departure {
            source,
            page,
            detail: format!("§12.5.6.23: {detail}"),
        });
    }
}

/// The warnings for what was found outside the region still holding the removed text, and for the
/// payloads of removed annotations that something else reaches (`traces`, ADR 3725).
fn repeated_elsewhere(
    source: usize,
    (survivors, unnamed, payloads): (Vec<String>, usize, Vec<String>),
) -> impl Iterator<Item = Warning> {
    let survivors = survivors.into_iter().map(|place| {
        format!(
            "§12.5.6.23: text the removal took, or a word or a number of it, also stands in {place}, \
             outside the region; it was written as the producer wrote it, and redacting it there is \
             the reader's own choice"
        )
    });
    // Many places hold common words, so they are counted and not named, and the count is said.
    let unnamed = (unnamed > 0).then(|| {
        format!(
            "§12.5.6.23: a word or a number of the text the removal took also stands in {unnamed} \
             more place(s) of the file, outside the region. Most often it is a common word; search the \
             new file for the names and the numbers that matter"
        )
    });
    let payloads = payloads.into_iter().map(|payload| {
        format!(
            "§12.5.6.23: {payload}, reached from elsewhere in the document; it was written \
             as the producer wrote it, and redacting it there is the reader's own choice"
        )
    });
    survivors
        .chain(unnamed)
        .chain(payloads)
        .map(move |detail| Warning {
            source,
            page: None,
            detail,
        })
}

/// The most things one line names as not searched; the rest are counted.
const MAX_UNSEARCHED: usize = 8;

/// The warning for what the search for the removed words could not read (ADR 10682), if there is any.
fn unsearched_line(unsearched: &[String]) -> Option<String> {
    let shown = unsearched.get(..MAX_UNSEARCHED).unwrap_or(unsearched);
    let more = match unsearched.len().saturating_sub(MAX_UNSEARCHED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    (!unsearched.is_empty()).then(|| {
        format!(
            "§12.5.6.23 and §7.11.4: {}{more} could not be searched for what was marked, because it \
             does not read as plain text here. It is written as the producer wrote it, so look in it",
            shown.join(", ")
        )
    })
}

/// The region's boxes and the annotations removed with it (`traces`), with what the report says
/// of them added to `removals`.
fn removed_with(
    document: &Document,
    (page, form_entries): (&Page, Option<u64>),
    regions: &[Redaction],
    index: usize,
    removals: &mut Vec<(Option<usize>, String)>,
) -> Removed {
    let boxes: Vec<[f32; 4]> = regions
        .iter()
        .flat_map(|region| region.boxes.iter().copied())
        .collect();
    let mut removed_annotations = traces::redactions(document, &page.dict);
    let redact_count = removed_annotations.len();
    let taken = annotations::taken(document, page, &boxes, form_entries);
    for id in taken.by_reference {
        if !removed_annotations.contains(&id) {
            removed_annotations.push(id);
        }
    }
    traces::with_popups(document, &page.dict, &mut removed_annotations);
    let at = index.saturating_add(1);
    if let Some(others) = removed_annotations.get(redact_count..)
        && !others.is_empty()
    {
        removals.push((Some(at), traces::removed_phrase(document, others)));
    }
    Removed {
        others: removed_annotations.len().saturating_sub(redact_count),
        annotations: removed_annotations,
        direct: taken.direct,
        words: taken.words,
        undrawn: taken.undrawn,
    }
}

/// The fonts the removal took codes in that nothing else uses (2324-D11, ADR 3962): each shows
/// no code outside the region on this page, is held by the page's own `/Resources` `/Font`, and
/// is referred to once in the whole document, through holders that are each referred to once.
///
/// A font another page, a form's own resources, an appearance stream or the interactive form's
/// `/DR` names is referred to more than once and is kept whole, because whatever else uses it
/// draws its glyphs. A Type 3 font is kept too: its glyphs are content streams the font needs to
/// remain a font (§9.6.4).
fn fonts_only_the_region_used(
    document: &Document,
    page: &Dictionary,
    fonts: &[ObjectId],
    counts: &HashMap<u32, usize>,
) -> Vec<ObjectId> {
    let once = |object: &Object| {
        object
            .as_reference()
            .is_none_or(|id| counts.get(&id.number) == Some(&1))
    };
    let Some(resources) = page.get("Resources").filter(|entry| once(entry)) else {
        return Vec::new();
    };
    let resources = document.resolve(resources);
    let Some(held) = resources
        .as_dict()
        .and_then(|resources| resources.get("Font"))
        .filter(|entry| once(entry))
    else {
        return Vec::new();
    };
    let held = document.resolve(held);
    let Some(held) = held.as_dict() else {
        return Vec::new();
    };
    let mut only: Vec<ObjectId> = held
        .iter()
        .filter_map(|(_, entry)| entry.as_reference())
        .filter(|id| fonts.contains(id) && counts.get(&id.number) == Some(&1))
        .filter(|id| {
            document
                .get(*id)
                .as_dict()
                .is_some_and(|font| describes_its_glyphs(document, font))
        })
        .collect();
    only.sort_by_key(|id| (id.number, id.generation));
    only.dedup();
    only
}

/// Whether a font is §9.6.4's Type 3, whose glyphs are content streams of its own.
fn is_type3(document: &Document, font: &Dictionary) -> bool {
    document
        .get_key(font, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Type3")
}

/// The warning for fonts only the region used that are written with what describes their glyphs
/// (ADR 4037): their program, `/ToUnicode` and `/Differences` may name the removed codes.
fn kept_fonts_phrase(fonts: &[ObjectId]) -> String {
    let objects = fonts
        .iter()
        .map(|id| format!("object {}", id.number))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "§12.5.6.23: the font(s) {objects} drew only inside the region on this page, and were \
         written as the producer wrote them, with whatever names or maps their glyphs: each is \
         held where other content may draw it (a form's, an inherited or a shared resource \
         dictionary) or is a Type 3 font, so its program could not be taken from this page \
         alone"
    )
}

/// Whether a font that is not Type 3 holds anything [`font_without_program`] leaves out.
fn describes_its_glyphs(document: &Document, font: &Dictionary) -> bool {
    let subtype = document.get_key(font, "Subtype");
    let subtype: Option<&[u8]> = subtype.as_name().map(Name::as_bytes);
    if subtype == Some(&b"Type3"[..]) {
        return false;
    }
    let descriptor_lists = |font: &Dictionary| {
        let descriptor = document.get_key(font, "FontDescriptor");
        descriptor.as_dict().is_some_and(|descriptor| {
            ["FontFile", "FontFile2", "FontFile3", "CharSet", "CIDSet"]
                .iter()
                .any(|key| descriptor.get(key).is_some())
        })
    };
    let descendants = document.get_key(font, "DescendantFonts");
    font.get("ToUnicode").is_some()
        || (subtype != Some(&b"Type0"[..]) && font.get("Encoding").is_some())
        || descriptor_lists(font)
        || descendants.as_array().is_some_and(|descendants| {
            descendants.iter().any(|descendant| {
                document
                    .resolve(descendant)
                    .as_dict()
                    .is_some_and(descriptor_lists)
            })
        })
}

/// The report's phrase for the fonts written without their programs.
fn stripped_phrase(fonts: &[ObjectId]) -> String {
    let objects = fonts
        .iter()
        .map(|id| format!("object {}", id.number))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "the font(s) {objects} showed only text the removal took, and were written without their \
         embedded programs, /Encoding, /CharSet, /CIDSet and /ToUnicode (§9.9, §9.10.3)"
    )
}

/// A font only the region used (`fonts_only_the_region_used`), written without what describes
/// its glyphs: the embedded program, `/ToUnicode`, a simple font's `/Encoding`, and the
/// descriptor's `/CharSet` and `/CIDSet`, which list the glyphs by name and by CID. A subset program holds the region's glyphs and its
/// `/ToUnicode` maps their codes back to the removed text, so either one restates it (§12.5.6.23
/// "remove all traces of the specified content"). The font's other entries, which Table 109 and
/// Table 119 require of it, are carried, so the codes left naming it still name a font.
fn font_without_program(
    assembly: &mut Assembly<'_>,
    document: &Document,
    id: ObjectId,
) -> Result<Object, Refusal> {
    let source = document.get(id);
    let Some(font) = source.as_dict() else {
        return carry(assembly, document, &source, 0);
    };
    let composite = document
        .get_key(font, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Type0");
    let mut written = Dictionary::new();
    for (key, value) in font.iter() {
        let value = match key.as_bytes() {
            b"ToUnicode" => continue,
            // A simple font's `/Encoding` is optional (Table 109) and its `/Differences` name the
            // glyphs; a Type 0 font's is its required `CMap` (Table 119), which names none.
            b"Encoding" if !composite => continue,
            b"FontDescriptor" => descriptor_without_program(assembly, document, value)?,
            b"DescendantFonts" => {
                let descendants = document.resolve(value);
                let mut array = Vec::new();
                for descendant in descendants.as_array().unwrap_or_default() {
                    let resolved = document.resolve(descendant);
                    let Some(cid_font) = resolved.as_dict() else {
                        array.push(carry(assembly, document, descendant, 0)?);
                        continue;
                    };
                    let mut copy = Dictionary::new();
                    for (key, value) in cid_font.iter() {
                        let value = if key.as_bytes() == b"FontDescriptor" {
                            descriptor_without_program(assembly, document, value)?
                        } else {
                            carry(assembly, document, value, 0)?
                        };
                        copy.insert(key.clone(), value);
                    }
                    let added = assembly
                        .add(Object::Dictionary(copy))
                        .map_err(|error| Refusal::Assembly(error.to_string()))?;
                    array.push(Object::Reference(added));
                }
                Object::Array(array.into())
            }
            _ => carry(assembly, document, value, 0)?,
        };
        written.insert(key.clone(), value);
    }
    Ok(Object::Dictionary(written))
}

/// A font descriptor without the entries that hold or list its glyphs, as a new object: Table 109
/// says a font's `/FontDescriptor` "shall be an indirect reference".
fn descriptor_without_program(
    assembly: &mut Assembly<'_>,
    document: &Document,
    value: &Object,
) -> Result<Object, Refusal> {
    let resolved = document.resolve(value);
    let Some(descriptor) = resolved.as_dict() else {
        return carry(assembly, document, value, 0);
    };
    let mut written = Dictionary::new();
    for (key, value) in descriptor.iter() {
        if matches!(
            key.as_bytes(),
            b"FontFile" | b"FontFile2" | b"FontFile3" | b"CharSet" | b"CIDSet"
        ) {
            continue;
        }
        written.insert(key.clone(), carry(assembly, document, value, 0)?);
    }
    let added = assembly
        .add(Object::Dictionary(written))
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    Ok(Object::Reference(added))
}

/// The warning for an associated file (§14.13) kept because what it is associated with was removed
/// only in part: the file is the producer's word on the whole, and which of it stands for the part
/// removed is not stated (ADR 9665).
fn kept_files_phrase(kept: &str) -> String {
    format!(
        "§12.5.6.23 and §14.13: {kept}; each was written as the producer wrote it, and may restate \
         what the removal took"
    )
}

/// The report's phrase for the property lists the walk restated (`marked`).
fn described(count: usize) -> String {
    format!(
        "{count} marked-content property list(s) whose sequence the removal reached were written \
         without /ActualText, /Alt and /E (§14.9)"
    )
}

/// The redaction's [`Departure`]s: the overlay each page did not draw (ADR 2868), and each entry
/// that described the removed content and was not written (ADR 3717).
fn report_departures(
    report: &mut Report,
    source: usize,
    overlays: Vec<(usize, String)>,
    mut invalidated: Vec<(Option<usize>, String)>,
    catalog_pieces: bool,
) {
    for (page, reasons) in overlays {
        report.departures.push(Departure {
            source,
            page: Some(page),
            detail: format!("§12.5.6.23: the content was removed; the overlay: {reasons}"),
        });
    }
    if catalog_pieces {
        invalidated.push((
            None,
            "the catalog's /PieceInfo, private data about content that changed".to_owned(),
        ));
    }
    for (page, what) in invalidated {
        report.departures.push(Departure {
            source,
            page,
            detail: format!(
                "§14.5 and §12.5.6.23: {what} not written; each described the content before \
                 the removal, and this program has no clock to date it again"
            ),
        });
    }
}

/// What a redacted page and the forms its removal edited state that described their content
/// before the removal, one phrase each, for the report ([`STALE_PAGE_ENTRIES`],
/// [`STALE_FORM_ENTRIES`], ADR 3717). §7.3.7 makes a null entry an absent one, so a null is not
/// reported; it is not written either.
fn stale_entries<'a>(
    document: &'a Document,
    page: &'a Dictionary,
    forms: &'a [FormEdit],
) -> impl Iterator<Item = String> + 'a {
    let stated = |dict: &Dictionary, keys: &[&[u8]]| stated_entries(document, dict, keys);
    let on_page = stated(page, &STALE_PAGE_ENTRIES);
    let page_phrase =
        (!on_page.is_empty()).then(|| format!("the page's {}", on_page.join(" and ")));
    // One phrase per form, however many placement copies it was written as (ADR 1363): each
    // copy carries the form's own dictionary, so what each left out is the same entries of the
    // same object.
    let mut ids: Vec<ObjectId> = Vec::new();
    for form in forms {
        if !ids.contains(&form.id) {
            ids.push(form.id);
        }
    }
    let form_phrases = ids.into_iter().filter_map(move |id| {
        let object = document.get(id);
        let on_form = object
            .as_stream()
            .map_or_default(|stream| stated(&stream.dict, &STALE_FORM_ENTRIES));
        let written = forms.iter().filter(|form| form.id == id).count();
        let copies = if written > 1 {
            format!(" (in each of the {written} streams it was written as, one per placement)")
        } else {
            String::new()
        };
        (!on_form.is_empty()).then(|| {
            format!(
                "form XObject {}'s {}{copies}",
                id.number,
                on_form.join(" and ")
            )
        })
    });
    page_phrase.into_iter().chain(form_phrases)
}

/// The entries by which each form the removal edited stood in for something of another file
/// ([`PROXY_ENTRIES`]), one phrase a form.
fn proxy_entries<'a>(
    document: &'a Document,
    forms: &'a [FormEdit],
) -> impl Iterator<Item = String> + 'a {
    let ids: BTreeSet<(u32, u16)> = forms
        .iter()
        .map(|form| (form.id.number, form.id.generation))
        .collect();
    ids.into_iter().filter_map(|(number, generation)| {
        let object = document.get(ObjectId::new(number, generation));
        let stated = stated_entries(document, &object.as_stream()?.dict, &PROXY_ENTRIES);
        (!stated.is_empty()).then(|| {
            format!(
                "form XObject {number}'s {} not written; it led to what the form stands in for",
                stated.join(" and ")
            )
        })
    })
}

/// Which of `keys` a dictionary states, each by its name and an `/AF` with the files it names.
fn stated_entries(document: &Document, dict: &Dictionary, keys: &[&[u8]]) -> Vec<String> {
    keys.iter()
        .filter_map(|key| {
            let (_, value) = dict
                .iter()
                .find(|(name, value)| name.as_bytes() == *key && **value != Object::Null)?;
            Some(if *key == b"AF" {
                format!("/AF ({})", traces::file_names(document, value))
            } else {
                format!("/{}", String::from_utf8_lossy(key))
            })
        })
        .collect()
}

/// What each image whose samples the removal destroyed stated of them before it, and is written
/// without ([`STALE_IMAGE_ENTRIES`]), one phrase per image.
fn stale_image_entries(document: &Document, images: &[ClearedImage]) -> Vec<String> {
    let mut ids: Vec<ObjectId> = images.iter().map(|image| image.id).collect();
    ids.sort_by_key(|id| id.number);
    ids.dedup();
    ids.into_iter()
        .filter_map(|id| {
            let object = document.get(id);
            let stream = object.as_stream()?;
            let stated = stated_entries(document, &stream.dict, &STALE_IMAGE_ENTRIES);
            (!stated.is_empty())
                .then(|| format!("image XObject {}'s {}", id.number, stated.join(" and ")))
        })
        .collect()
}

/// One image `XObject` whose samples the removal destroyed: its object, the re-encoded
/// `FlateDecode` bytes, and how the writer must describe them.
struct ClearedImage {
    /// The object whose stream is replaced, or copied where it is shared.
    id: ObjectId,
    /// Whether the replacement is a copy this page alone draws (§12.5.6.23 and the sharing rule
    /// in [`Walk::owns`]).
    private: bool,
    /// Which of the picture's copies this is, where its placements lose different samples
    /// ([`placements`]): named by the placements that draw it and by nothing else.
    copy: Option<usize>,
    /// The picture this mask was cleared for, and which of its copies. A mask two pictures name is
    /// cleared for each apart, since each places it on itself.
    of: Option<(ObjectId, Option<usize>)>,
    /// Whether this is a picture the page draws or the §8.9.6.3 / §11.6.5.2 mask of one, so the
    /// report counts the pictures and not the masks that travel with them.
    role: Role,
    /// The cleared samples, re-encoded `FlateDecode` — or `JPXDecode` where a component is
    /// deeper than Table 87's sixteen bits or signed ([`OwnRaster::written_as_jpx`]).
    encoded: Vec<u8>,
    /// Whether a region covered any sample, so that the source's object holds something
    /// that was marked.
    is_touched: bool,
    /// Whether a component's cleared samples were set to 1 rather than the domain's zero, whose
    /// code its depth lacks ([`deep::cleared_floor`]).
    raised: bool,
    /// How [`build_cleared_image`] describes the samples: the source dictionary carried, carried
    /// with the codec's depth restated, or a `JPXDecode` image's own description.
    written: Described,
    /// §7.4.9's opacity channel, cleared under the same placements and re-encoded `FlateDecode`,
    /// where a `JPXDecode` image stated a non-zero `/SMaskInData`: Table 87 has the processor
    /// "create a soft-mask image from the information", and this is that image, written.
    opacity: Option<Vec<u8>>,
    /// The grid the samples are written on, where they were cut ([`split`]).
    grid: Option<ImageLayout>,
}

/// Whether a cleared image is a picture or a mask that belongs to one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// An image the content draws with `Do`.
    Picture,
    /// A §11.6.5.2 soft-mask image named by a picture's `/SMask`.
    SoftMask,
    /// A §8.9.6.3 explicit mask named by a picture's `/Mask`.
    ExplicitMask,
}

/// Where a cleared image's samples come from before the region is cleared.
///
/// Every codec's output is the image's sample data, which Table 87 says of `/BitsPerComponent`:
/// it "shall be consistent with the size of the data samples that the filter delivers". So an
/// image behind a codec is carried in the domain its dictionary describes, exactly as a
/// codec-free one is, and only the encoding changes (ADR 1371).
#[derive(Clone)]
enum Source {
    /// A codec-free image, whose packed samples are read from the stream at clearing time.
    Packed,
    /// The samples a `DCTDecode`, `CCITTFaxDecode` or `JBIG2Decode` filter delivered, or the
    /// one-bit samples of a `JPXDecode` image mask, packed as the dictionary describes them
    /// ([`pdf_model::image::filter_samples`]).
    Filtered(Arc<[u8]>),
    /// A `JPXDecode` image's own integers, whose depth and colour space the codec decided and
    /// the written dictionary must state ([`OwnRaster`], ADRs 1333 and 1371).
    Own(Decoded),
}

impl Source {
    /// What the colour components' and the opacity channel's cleared samples are held at least
    /// to, where a component's zero cannot be written back ([`deep::cleared_floor`]): only a
    /// `JPXDecode` image's own integers reach a depth that has one.
    fn cleared_floor(&self) -> (Option<Vec<u32>>, Option<Vec<u32>>) {
        match self {
            Self::Own(decoded) => (
                deep::cleared_floor(&decoded.own.depths),
                decoded
                    .opacity
                    .as_ref()
                    .and_then(|_| deep::cleared_floor(&[decoded.own.opacity_depth])),
            ),
            Self::Packed | Self::Filtered(_) => (None, None),
        }
    }
}

/// How a cleared image's dictionary is written, decided by its [`Source`].
#[derive(Clone)]
enum Described {
    /// The source dictionary, with only the encoding replaced.
    Carried,
    /// The source dictionary with the codec's encoding replaced and `/BitsPerComponent` stated
    /// as the depth the filter delivered.
    Filtered {
        /// Bits per component the filter delivered.
        bits: usize,
    },
    /// A `JPXDecode` image's own samples, described by [`own_dictionary`].
    Own {
        /// The grid the samples are written on.
        layout: ImageLayout,
        /// Their description.
        own: Arc<OwnRaster>,
    },
}

/// How a `JPXDecode` image's own samples are described once they are written under
/// `FlateDecode`: what [`Source::Own`] carries beside its samples (ADRs 1333, 1371).
///
/// The samples are the decoder's integers unchanged, so every entry that described them in the
/// source still does — the colour space the dictionary stated, `/Intent`, a colour-key `/Mask`,
/// a mask's `/Matte` — and is carried. What is restated is what the codec had decided and a
/// `FlateDecode` stream must say: the depth, and the colour space where it was the codestream's.
#[derive(Clone)]
struct OwnRaster {
    /// The colour space the samples are in.
    space: pdf_model::image::JpxSpace,
    /// The depth of the field the samples are cleared in: 8 where every component is eight bits
    /// or fewer, 16 to sixteen, and 24 above, where they are written back as JPEG 2000 at each
    /// component's own depth ([`Self::written_as_jpx`]).
    bits: usize,
    /// The `/Decode` to state: the pairs the source's samples were read through, each component's
    /// own depth widened to [`Self::bits`] keeping its integers and moving the pair's far end so
    /// that §8.9.5.2's map gives every integer the value it had ([`widened_decode`]).
    decode: Vec<f32>,
    /// The same for the opacity channel's soft-mask image, which Table 143 lets state a
    /// `/Decode` of its own.
    opacity_decode: Vec<f32>,
    /// Whether `/SMaskInData` 2 multiplied the colour by the opacity, which the written soft-mask
    /// image then states as §11.6.5.2's `/Matte` of the space's zero.
    premultiplied: bool,
    /// Each component's own depth, which its integers are still at.
    depths: Vec<u8>,
    /// The opacity channel's own depth, where one is carried.
    opacity_depth: u8,
    /// The `/Decode` pair a reader maps each component through at its own depth.
    pairs: Vec<(f32, f32)>,
    /// Which components the codestream's `Ssiz` states signed, the colour components first and
    /// the opacity channel last, or empty where none is (ADR 2481).
    signed: Vec<bool>,
    /// What the samples go back in where [`Self::written_as_jpx`]: a file carrying the first
    /// colour specification box the source stated, which a file of a colour count JP2 does not
    /// enumerate needs (ADR 2480), or a raw codestream as the source was (ADR 7053).
    container: deep::Container,
}

impl OwnRaster {
    /// Whether the samples go back as JPEG 2000 rather than `FlateDecode`: a component deeper
    /// than the sixteen bits Table 87 gives any other filter's samples — "\[t]he value shall be
    /// 1 , 2 , 4 , 8 , or (from PDF 1.5) 16" — has no other field to be written in (ADR 2470),
    /// and a signed component has no statement of its sign in any other filter's samples
    /// (ADR 2481).
    fn written_as_jpx(&self) -> bool {
        self.bits > 16 || self.signed.iter().any(|signed| *signed)
    }
}

/// Groups **one page's** image clears by object and destroys each image's samples once.
///
/// A page may draw one image twice, so the placements that lose the same samples of one object share
/// a single cleared stream, and those that lose others have one of their own ([`placements`],
/// §12.5.6.23). The grouping is per page rather than per document because a
/// shared image's destroyed samples are this page's alone: two pages redacting the same object
/// get a copy each, cleared under their own placements, and the original keeps the picture every
/// unredacted placement draws.
fn clear_images(
    document: &Document,
    clears: Vec<ImageClear>,
) -> Result<Vec<ClearedImage>, Refusal> {
    // By object number, so that one document always gives one file: each cleared image takes the
    // next object number of the output in the order it leaves here (ADR 10213).
    let mut grouped: BTreeMap<_, Vec<ImageClear>> = BTreeMap::new();
    for clear in clears {
        let which = (clear.image_id, clear.copy, clear.of);
        grouped.entry(which).or_default().push(clear);
    }
    let mut cleared: Vec<ClearedImage> = Vec::with_capacity(grouped.len());
    for ((id, copy, of), placements) in grouped {
        let object = document.get(id);
        let stream = object.as_stream().ok_or_else(|| {
            Refusal::Assembly(format!(
                "§8.9.5: image object {} is not a stream where its samples must be destroyed",
                id.number
            ))
        })?;
        let ClearedSamples {
            encoded,
            written,
            opacity,
            grid,
        } = cleared_image_samples(document, stream, &placements).map_err(|detail| {
            Refusal::Assembly(format!("§12.5.6.23: image object {}: {detail}", id.number))
        })?;
        let private = placements.iter().any(|clear| clear.private);
        let role = placements.first().map_or(Role::Picture, |clear| clear.role);
        let is_touched = placements.iter().any(takes_any);
        let raised = placements.first().is_some_and(|clear| {
            let (floor, opacity_floor) = clear.source.cleared_floor();
            floor.is_some() || opacity_floor.is_some()
        });
        cleared.push(ClearedImage {
            id,
            private,
            copy,
            of,
            role,
            encoded,
            is_touched,
            raised,
            written,
            opacity,
            grid,
        });
    }
    Ok(cleared)
}

/// A page whose redactions were applied: the object it is, the slot it takes in the output, and
/// the content stream with the removed bytes gone.
struct AppliedPage {
    /// The page's number, counted from 1.
    number: usize,
    page_id: ObjectId,
    placed: ObjectId,
    content: Vec<u8>,
    /// The resource dictionary in effect for the page, after §7.7.3.4's inheritance — what a
    /// private replacement is written into where the page's own entry is shared.
    resources: Dictionary,
    /// The images whose samples this page's removal destroyed.
    images: Vec<ClearedImage>,
    /// The forms whose content this page's removal edited.
    forms: Vec<FormEdit>,
    /// Graphics state dictionaries the edited content names that the page's resources gain.
    states: Vec<(Vec<u8>, Dictionary)>,
    /// The new objects the edited content names.
    names: Names,
    /// The producer's content streams of the page, with what was cut from each.
    parts: Vec<kept::Part>,
    /// Each Table 195 `/RO` form the content draws after the removal, by the `/XObject` name the
    /// page's resources gain for it.
    overlays: Vec<(Vec<u8>, ObjectId)>,
    /// The region and the annotations removed with it.
    removed: Removed,
    /// Each marked-content sequence with an identifier the removal reached.
    reached: Vec<marked::Reached>,
    /// The shadings and patterns whose located data this page destroyed in their own place,
    /// because nothing else the output draws names them (ADR 3861).
    located_in_place: Vec<ObjectId>,
    /// The shadings and patterns written directly in inherited resources whose holders this page
    /// restates with its replacements, because nothing else the output draws names them
    /// (ADR 3869).
    direct_in_place: Vec<undrawn::DirectEntry>,
    /// The text the removal took, in runs.
    runs: Vec<String>,
    /// The fonts only the region used, written without their programs (`fonts_only_the_region_used`).
    stripped_fonts: Vec<ObjectId>,
    /// The page's `/VP` without the point data of the viewports the region meets, where it had any.
    viewports: Option<viewports::Restated>,
}

/// A redacted page's region, and the annotations removed with it.
struct Removed {
    /// The `/Redact` annotations, those the region takes ([`annotations`]), and the popup of each
    /// (`traces`).
    annotations: Vec<ObjectId>,
    /// The places in `/Annots` of the annotations written directly in it that the region takes.
    direct: HashSet<usize>,
    /// How many of [`Self::annotations`] are no redaction's: those the region takes and the popups.
    others: usize,
    /// The words the annotations taken were drawn in or state, which are looked for elsewhere.
    words: Vec<String>,
    /// How many annotations stay that this reader could not draw ([`annotations`]).
    undrawn: usize,
}

/// One `/Redact` annotation's region and what it states is drawn over the region afterwards.
struct Redaction {
    /// The region to remove, as bounding boxes in default user space.
    boxes: Vec<[f32; 4]>,
    /// Table 195's `/RO`, `/IC` and `/OverlayText`, read ([`overlay::stated`]).
    overlay: overlay::Stated,
}

/// Every `/Redact` annotation on a page, with its region read from `/QuadPoints` or `/Rect`, or
/// which of them states neither as numbers. `fills` is [`overlay::stated`]'s.
fn redactions(document: &Document, page: &Page, fills: bool) -> Result<Vec<Redaction>, String> {
    let annots = document.get_key(&page.dict, "Annots");
    let Some(items) = annots.as_array() else {
        return Ok(Vec::new());
    };
    let is_redaction = |dict: &Dictionary| {
        document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Redact")
    };
    // What the written file must not carry, and so what an overlay's form may not reach: the
    // page's original content streams, which the edited stream replaces, and the annotations
    // §12.5.6.23 removes.
    let mut removed: Vec<ObjectId> = Vec::new();
    if let Some(contents) = page.dict.get("Contents") {
        removed.extend(contents.as_reference());
        let parts = document.resolve(contents);
        if let Some(parts) = parts.as_array() {
            removed.extend(parts.iter().filter_map(Object::as_reference));
        }
    }
    for item in items {
        if let Object::Reference(id) = item
            && document.resolve(item).as_dict().is_some_and(is_redaction)
        {
            removed.push(*id);
        }
    }
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let resolved = document.resolve(item);
        let Some(dict) = resolved.as_dict() else {
            continue;
        };
        if !is_redaction(dict) {
            continue;
        }
        let boxes = region_boxes(document, dict);
        if boxes.is_empty() {
            let named = item.as_reference().map_or_else(
                || format!("/Annots entry {}, a direct object", index.saturating_add(1)),
                |id| format!("object {}", id.number),
            );
            return Err(format!(
                "Table 195: the /Redact annotation ({named}) states no region this removal can \
                 read, neither eight numbers a quadrilateral in /QuadPoints nor four in /Rect, so \
                 what it asks to have removed is not known; the page is refused rather than \
                 written without the annotation and with the content"
            ));
        }
        let overlay = overlay::stated(document, dict, &removed, (&boxes, fills));
        out.push(Redaction { boxes, overlay });
    }
    Ok(out)
}

/// Table 195's region: `/QuadPoints`' `8×n` quadrilaterals as bounding boxes, else `/Rect`.
fn region_boxes(document: &Document, dict: &Dictionary) -> Vec<[f32; 4]> {
    if let Some(values) = numbers(document, dict, "QuadPoints")
        && !values.is_empty()
        && values.len().is_multiple_of(8)
    {
        return values
            .as_chunks::<8>()
            .0
            .iter()
            .map(|points| bbox_of_points(points))
            .collect();
    }
    match numbers(document, dict, "Rect") {
        Some(rect) if rect.len() >= 4 => vec![[
            rect[0].min(rect[2]),
            rect[1].min(rect[3]),
            rect[0].max(rect[2]),
            rect[1].max(rect[3]),
        ]],
        _ => Vec::new(),
    }
}

/// An array of numbers, each resolved and finite; `None` where the entry is not such an array. One
/// item that is no number makes it none: read without that item, every number after it would stand
/// for its neighbour.
fn numbers(document: &Document, dict: &Dictionary, key: &str) -> Option<Vec<f32>> {
    document
        .get_key(dict, key)
        .as_array()?
        .iter()
        .map(|item| {
            document
                .resolve(item)
                .as_number()
                .map(narrow)
                .filter(|value| value.is_finite())
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a coordinate outside f32's range cannot place anything on a page"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// The axis-aligned bounding box of a flat `[x0, y0, x1, y1, …]` point list.
fn bbox_of_points(points: &[f32]) -> [f32; 4] {
    let mut bbox = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for pair in points.as_chunks::<2>().0 {
        bbox[0] = bbox[0].min(pair[0]);
        bbox[1] = bbox[1].min(pair[1]);
        bbox[2] = bbox[2].max(pair[0]);
        bbox[3] = bbox[3].max(pair[1]);
    }
    bbox
}

/// Two axis-aligned boxes overlap, touching edges excluded (a touch removes nothing).
fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// The box `region` holds every point of the box `inner`, edges included.
fn holds(region: [f32; 4], inner: [f32; 4]) -> bool {
    region[0] <= inner[0] && region[1] <= inner[1] && region[2] >= inner[2] && region[3] >= inner[3]
}

/// A page's content stream with the region's content removed, how many glyphs went, and which
/// image `XObject`s the page's placements ask the removal to clear (§12.5.6.23).
struct PageEdit {
    content: Vec<u8>,
    /// What was edited to make [`Self::content`], by places in the producer's.
    edits: Edits,
    removed: usize,
    clears: Vec<ImageClear>,
    /// How many inline images (§8.9.7) this page spliced — each had its region samples
    /// destroyed in the content stream, so each counts among the report's destroyed images.
    inline_images: usize,
    /// How many of those a read-back walk found spliced differently from the written file
    /// (`verify`).
    inline_held: usize,
    /// The painted paths a read-back walk saw (`verify`), empty on the walk that removes.
    painted_again: Vec<u8>,
    /// How many painted paths (§8.5) this page cut to the region's complement.
    paths: usize,
    /// The form `XObject`s whose own content streams the removal edited (§8.10).
    forms: Vec<FormEdit>,
    /// Graphics state dictionaries the edited page content names that its resources must gain.
    states: Vec<(Vec<u8>, Dictionary)>,
    /// The new objects the edited page content names (ADR 1363).
    names: Names,
    /// Each marked-content sequence with an identifier the removal reached (`marked`).
    reached: Vec<marked::Reached>,
    /// How many inline property lists lost their describing entries.
    described: usize,
    /// Each marked-content sequence tagged `/AF` the removal reached, with its files (§14.13.5).
    associated: Vec<String>,
    /// The text-layer index of each code the removal took.
    removed_codes: Vec<usize>,
    /// The fonts the removal took codes in and that show no code outside the region on this
    /// page (2324-D11, ADR 3962).
    fonts_only_in_region: Vec<ObjectId>,
    /// The text those codes read back as, in runs (`traces::removed_runs`).
    runs: Vec<String>,
    /// How many comments and strings that no operator shows went from the streams the removal writes
    /// ([`unread`]).
    unshown: usize,
}

/// What a page's edited streams name that the producer's resources do not hold (ADR 1363).
struct Names {
    /// Form copies the page content names, which its resources must gain.
    forms: AddedForms,
    /// Image copies the page content names, which its resources must gain.
    images: AddedImages,
    /// Shading and pattern entries of the page's resources whose located data were destroyed.
    overrides: Overrides,
    /// Every destruction of located shading data the page's streams name, by what it replaces; in that
    /// order, because what is written under each takes the next object number ([`place_located`]).
    located: BTreeMap<located::Key, located::Built>,
    /// The entries the page also draws as the producer wrote them, whose objects therefore stay.
    still_shown: HashSet<located::Key>,
    /// Each form the region met at one placement and missed at another, whose object therefore
    /// stays.
    missed_forms: HashSet<ObjectId>,
    /// The same for the images, a picture's masks with it.
    missed_images: HashSet<ObjectId>,
    /// Those of both that a stream no walk enters may draw ([`placements::Seen::drawn_unread`]).
    drawn_unread: HashSet<ObjectId>,
    /// What else stays though a region covers it ([`kept`]).
    left: kept::Left,
    /// Graphics states the page content names that establish a soft mask on a group's copy.
    masks: AddedMasks,
}

/// One image `XObject` placement the removal clears: which object, the transform that placed its
/// unit square into the display list's space, and the page's region boxes in that same space.
#[derive(Clone)]
struct ImageClear {
    /// The image `XObject` to overwrite.
    image_id: ObjectId,
    /// The placement: the unit square \[0,1]² of image space maps through this into the display
    /// list's coordinates, where the region boxes are.
    ctm: Transform,
    /// The display-space region boxes a sample's area is tested against.
    regions: Arc<[[f32; 4]]>,
    /// The sample grid and packing, read once at planning time so the clearing needs no
    /// resources: width, height, colour components, and bits per component (§8.9.5).
    layout: ImageLayout,
    /// Whether the image object is shared, so the destroyed samples must be written as a copy
    /// this page alone draws and the original left holding the picture another placement shows.
    private: bool,
    /// Whether this placement is a picture's or the mask of one, which the report counts apart.
    role: Role,
    /// Where the samples come from: the stream itself for a codec-free image, and for one behind
    /// a codec the samples decoded at planning time, because a codec's bytes are not samples and
    /// the destruction cannot address the packed grid the source stream carries.
    source: Source,
    /// The sample a cleared place takes, one integer per component, where it is not the
    /// domain's zero: a picture pre-blended with §11.6.5.2's matte colour takes the matte
    /// itself, which is Table 144's `c′ = m + α × (c − m)` at the zero opacity its cleared
    /// soft mask states there (ADR 1333).
    fill: Option<Vec<u32>>,
    /// How the samples are cut at this placement ([`split`]).
    split: Split,
    /// [`ClearedImage::copy`].
    copy: Option<usize>,
    /// [`ClearedImage::of`].
    of: Option<(ObjectId, Option<usize>)>,
}

/// A `JPXDecode` image's own samples, with §7.4.9's opacity channel beside them where the
/// codestream carried one.
#[derive(Clone)]
struct Decoded {
    /// The decoder's integers, laid out as the placement's [`ImageLayout`] describes.
    samples: Arc<[u8]>,
    /// One opacity sample per pixel, on the same grid, where `/SMaskInData` is non-zero, at
    /// [`OwnRaster::bits`].
    opacity: Option<Arc<[u8]>>,
    /// How the samples are described.
    own: Arc<OwnRaster>,
}

/// What [`Walk::stated_masks`] found in a picture's dictionary.
#[derive(Default)]
struct StatedMasks {
    /// The mask streams, each to be cleared as an image of its own.
    stated: Vec<StatedMask>,
    /// The soft mask's §11.6.5.2 `/Matte`, where it states one.
    matte: Option<Vec<f32>>,
}

/// A mask an image dictionary names by reference, to be cleared as an image of its own.
struct StatedMask {
    /// The mask's object.
    id: ObjectId,
    /// Which of the two masks it is.
    role: Role,
}

/// One form `XObject` (§8.10) whose own content stream the removal edited.
///
/// A form's marks are described inside its own stream, so removing the marks it draws under the
/// region is an edit of *that* stream rather than of the page's. Whether the edited stream
/// replaces the form or becomes a copy this page alone draws is decided by whether the form is
/// the page's own: see [`Walk::owns`].
#[derive(Clone)]
struct FormEdit {
    /// The form object the page's resources name.
    id: ObjectId,
    /// Its content stream with the region's marks removed.
    content: Vec<u8>,
    /// Whether the form is shared, so the edited stream must be a copy placed for this page and
    /// the original left holding the marks the other pages' placements draw.
    private: bool,
    /// The resource dictionary the form's names were resolved in — its own, or the page's where
    /// it states none — which is what it is written with when [`Self::states`] adds to it.
    resources: Dictionary,
    /// Graphics state dictionaries the edited stream names that its resources must gain.
    states: Vec<(Vec<u8>, Dictionary)>,
    /// Copies of forms the edited stream draws under new names, which its resources must gain.
    forms: AddedForms,
    /// Copies of images the same way.
    images: AddedImages,
    /// Shading and pattern entries of its resources whose located data the removal destroyed.
    overrides: Overrides,
    /// Graphics states its edited stream names that establish a soft mask on a group's copy.
    masks: AddedMasks,
    /// Whether this is one placement's own copy of a form drawn more than once, written into a
    /// slot of its own and named by the placements that draw it rather than replacing the form or
    /// standing in for it on the page (ADR 1363).
    placement_copy: bool,
}

/// An image's sample layout: enough of §8.9.5 to address one packed sample.
#[derive(Clone, Copy)]
struct ImageLayout {
    width: usize,
    height: usize,
    components: usize,
    bits: usize,
}

/// The operator's ceilings one page's walk is held to: the `Budget`'s and the plan's.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ceilings {
    /// [`RedactPlan::image_samples`], or the viewer's own budget where it states none.
    pub(super) image_samples: u64,
    /// `Budget::form_entries`: the nested content streams one page may enter (ADR 6709).
    pub(super) form_entries: Option<u64>,
}

/// [`pdf_model::content::interpret`] under a host's allowance of nested content streams — the
/// same interpretation where it states none (ADR 6709).
pub(super) fn interpret_allowed(
    document: &Document,
    page: &Page,
    form_entries: Option<u64>,
) -> Interpretation {
    let mut state = pdf_model::view::ViewState::of(document);
    state.set_form_entry_allowance(form_entries);
    // The walk enters a soft mask's group at its `gs` and takes each code's box from the layer.
    state.count_mask_text(true);
    // The walk enters every form, a hidden one too, so the interpreter enters it hidden and
    // places its codes, as it places a hidden section's (2324-D14, ADR 9423).
    state.enter_hidden_forms(true);
    pdf_model::content::interpret_with(document, page, &state)
}

/// Plans one page's removal, or refuses it by name (trap 5: never cut it wrong).
fn plan_page(
    document: &Document,
    page: &Page,
    regions: &[Redaction],
    (counts, ceilings): (&HashMap<u32, usize>, Ceilings),
) -> Result<PageEdit, String> {
    let content = page.content(document);
    let boxes: Vec<[f32; 4]> = regions
        .iter()
        .flat_map(|region| region.boxes.iter().copied())
        .collect();
    walk_page(
        document,
        page,
        &boxes,
        (counts, ceilings),
        (&content, false),
    )
}

/// [`plan_page`]'s walk of one content stream under the region boxes in default user space:
/// the page's own content, or — where `reading_back` — the part of a written page's content
/// that comes before the `/RO` forms drawn over the region (`verify`).
fn walk_page(
    document: &Document,
    page: &Page,
    boxes: &[[f32; 4]],
    (counts, ceilings): (&HashMap<u32, usize>, Ceilings),
    (content, reading_back): (&[u8], bool),
) -> Result<PageEdit, String> {
    let draw = crate::render::page_to_draw(page, None, false);
    let interpretation = interpret_allowed(document, &draw, ceilings.form_entries);
    // The walk reads the page through this interpretation, and what was drawn stops at the
    // refused placement, so a page past the allowance is refused before it is walked.
    if let Some(refusal) = interpretation.past_form_entry_allowance() {
        return Err(refusal.to_string());
    }
    let base = base_transform(page);
    let region_boxes: Arc<[[f32; 4]]> = boxes.iter().map(|user| map_box(base, *user)).collect();

    // An object the region meets differently at two of its placements is one stream asked to be
    // written two ways; one walk finds which, and the next writes each placement's own
    // ([`placements`], ADR 1363).
    let mut plan = placements::Plan::default();
    for _ in 0..placements::MAX_WALKS {
        let mut walk = Walk::new(
            document,
            page,
            &interpretation,
            Arc::clone(&region_boxes),
            counts,
        );
        walk.image_samples = ceilings.image_samples;
        walk.form_entries = ceilings.form_entries;
        walk.reading_back = reading_back;
        walk.plan = plan;
        match walk.run(content)? {
            Walked::Settled(mut edit) => {
                edit.runs = traces::removed_runs(&interpretation, &edit.removed_codes);
                // What is read back is what the removal wrote, which holds none of it.
                if !reading_back {
                    edit.drop_what_nothing_shows(document, &page.resources);
                }
                return Ok(*edit);
            }
            Walked::Again(next) => plan = next,
        }
    }
    Err(format!(
        "§8.10.1: the region meets forms of this page differently at their placements, and those \
         in them, more than {} deep; the page is refused rather than walked for ever",
        placements::MAX_WALKS
    ))
}

impl PageEdit {
    /// Takes out of the streams the removal writes what no operator shows ([`unread`]).
    fn drop_what_nothing_shows(&mut self, document: &Document, resources: &Dictionary) {
        let sought = words::Sought::of(self.runs.iter().map(String::as_str));
        let is_cut = !self.edits.is_empty();
        let stream = (self.content.as_slice(), resources);
        if let Some((content, count)) = unread::without(document, stream, &sought, is_cut) {
            self.content = content;
            self.unshown = self.unshown.saturating_add(count);
        }
        for form in &mut self.forms {
            let stream = (form.content.as_slice(), &form.resources);
            if let Some((content, count)) = unread::without(document, stream, &sought, true) {
                form.content = content;
                self.unshown = self.unshown.saturating_add(count);
            }
        }
    }
}

/// What one walk of a page came to.
enum Walked {
    /// The page's edit, every placement written as it asked.
    Settled(Box<PageEdit>),
    /// Placements disagree otherwise than the walk's plan has it, so the page is walked under this.
    Again(placements::Plan),
}

/// A user-space box mapped through the base transform into the display list's coordinates.
///
/// The four corners are mapped and their bounding box taken, so a rotation on the page widens
/// the box rather than shearing it — which over-removes and never under-removes (safe).
fn map_box(base: Transform, user: [f32; 4]) -> [f32; 4] {
    let corners = [
        base.apply(Point::new(user[0], user[1])),
        base.apply(Point::new(user[2], user[1])),
        base.apply(Point::new(user[2], user[3])),
        base.apply(Point::new(user[0], user[3])),
    ];
    let flat: Vec<f32> = corners
        .iter()
        .flat_map(|point| [point.x, point.y])
        .collect();
    bbox_of_points(&flat)
}

/// How a font's codes are read from a show string's bytes, and where each one marks the page.
///
/// The code is the unit of removal, so the walk has to split a string exactly where a reader
/// does; the cut is held to the interpreter by the code count as well (trap 13). ADR 1351.
#[derive(Clone)]
enum Codes {
    /// A simple font with a glyph program (§9.6): one byte, one code, marking within the box the
    /// interpreter placed.
    Simple,
    /// A Type 3 font (§9.6.4): one byte, one code — a simple font — whose glyph is a content
    /// stream that may mark outside the advance box, so each code is tested against the box its
    /// own description declares ([`Type3Marks`]).
    Type3(Arc<Type3Marks>),
    /// A composite font (§9.7): each code as long as the `CMap`'s codespace ranges make it, which
    /// is how many bytes §9.7.6.2 extracts from the string for each successive code.
    Composite(Arc<CompositeCodes>),
}

/// What the walk needs of a composite font: how its codes are delimited, and — in writing mode 1
/// — how far each one moves the pen.
struct CompositeCodes {
    /// The `CMap` the font loader resolves ([`pdf_font::composite_cmap`]).
    cmap: pdf_font::cmap::CMap,
    /// §9.7.4.3's vertical displacements where the `CMap`'s `/WMode` is 1, `None` in writing
    /// mode 0.
    ///
    /// In writing mode 1 §9.4.4's displacement is `ty`, computed from the glyph's `w1`, which the
    /// placed quadrilateral does not carry: the quad is the glyph's horizontal box moved back by
    /// its position vector. So a removed code's advance is read from `/W2` and `/DW2` — the
    /// numbers the interpreter moved the pen by — rather than from the quad (ADR 1363).
    vertical: Option<pdf_font::VerticalDisplacements>,
}

impl CompositeCodes {
    /// The CID a code selects, as the font loader selects it: the `CMap`'s mapping, else its
    /// `notdef` mapping, else CID 0 (§9.7.6.3).
    fn cid(&self, code: &[u8]) -> u32 {
        let code = self.cmap.next_code(code);
        self.cmap
            .cid(code)
            .or_else(|| self.cmap.notdef_cid(code))
            .unwrap_or(0)
    }
}

/// What the walk needs of a Type 3 font to say where one of its glyphs marks the page.
///
/// §9.6.4 states two boxes, and between them every glyph has one: Table 111's `d1` operands are
/// the glyph's bounding box, of which it says "\[t]he declared bounding box shall be correct - in
/// other words, sufficiently large to enclose the entire glyph", and Table 110's `/FontBBox` is "the smallest rectangle
/// enclosing all marks that would result if all of the glyphs of the font were placed with their
/// origins coincident". A `d0` glyph declares no box of its own, so the font's is the one that
/// holds — unless all four of its numbers are zero, where the clause withdraws it ("a PDF
/// processor shall make no assumptions about glyph sizes based on the font bounding box") and the
/// glyph's own marks are measured instead ([`type3`]). ADRs 1351, 1363.
struct Type3Marks {
    /// The font, for §9.6.4's steps a) and b) and its `/FontMatrix`.
    font: pdf_model::type3::Type3Font,
    /// `/FontBBox` in glyph space, or `None` where every element is zero.
    font_box: Option<[f64; 4]>,
    /// The box of each glyph already asked for, so that a glyph shown again is not run again.
    known: std::sync::Mutex<KnownBoxes>,
}

/// The boxes [`Type3Marks::glyph_box`] has answered with, and the work it took.
///
/// Running a description is an interpretation of its own, and a page of text shows each glyph many
/// times: 2 000 occurrences of one glyph were 2 000 runs, and are one (ADR 10454). A stated box
/// depends on the code alone; a measured one on the line width and miter limit the description
/// inherits as well.
#[derive(Default)]
struct KnownBoxes {
    /// Each code whose box is stated, and each with no description to have one.
    stated: HashMap<u8, Option<[f64; 4]>>,
    measured: HashMap<(u8, [u64; 2]), Option<[f64; 4]>>,
    /// How many descriptions were read or run rather than remembered.
    readings: usize,
}

impl Type3Marks {
    /// The glyph-space box a code's glyph description marks within, `Ok(None)` where the code
    /// reaches no description (§9.6.4 step b): "no glyph shall be painted") or the description
    /// paints nothing, or a refusal where its marks cannot be measured.
    ///
    /// The declared box where there is one — `d1`'s, else `/FontBBox` — and for a `d0` glyph under
    /// an all-zero `/FontBBox` the box its own marks are measured to fill when the description is
    /// run ([`type3::measured_marks`], ADR 1363). `stroke` is the line width and miter limit in
    /// force at the text-showing operator, which the description inherits. Beside it, what reading
    /// it cost of [`MAX_WALKED`]: nothing where it was remembered.
    fn glyph_box(
        &self,
        document: &Document,
        page: &Page,
        (stroke, form_entries): ((f64, f64), Option<u64>),
        code: u8,
    ) -> Result<(Option<[f64; 4]>, u64), String> {
        let key = (code, [stroke.0.to_bits(), stroke.1.to_bits()]);
        let mut known = self
            .known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let remembered = known.stated.get(&code).or_else(|| known.measured.get(&key));
        if let Some(answer) = remembered {
            return Ok((*answer, 0));
        }
        known.readings = known.readings.saturating_add(1);
        let Some(stream) = self.font.glyph(document, u32::from(code)) else {
            known.stated.insert(code, None);
            return Ok((None, ENTRY_CHARGE));
        };
        let data = document.decoded_stream_data(&stream);
        let work = entry_work(data.as_deref().unwrap_or_default());
        let declared = data.and_then(|data| declared_glyph_box(&data));
        if let Some(stated) = declared.or(self.font_box) {
            known.stated.insert(code, Some(stated));
            return Ok((Some(stated), work));
        }
        // A refusal is not remembered: it refuses the page, so it is met once either way.
        let answer =
            type3::measured_marks(document, page, &self.font, &stream, (stroke, form_entries))?;
        known.measured.insert(key, answer);
        // The description is decoded a second time to be run.
        let work = work.saturating_mul(2).saturating_add(MEASURING_CHARGE);
        Ok((answer, work))
    }
}

/// The bounding box a Type 3 glyph description's `d1` declares (Table 111), or `None` where the
/// description begins with anything else.
///
/// Table 110 requires the stream to "include as its first operator either d0 or d1", so only the
/// first operator is read.
fn declared_glyph_box(data: &[u8]) -> Option<[f64; 4]> {
    let mut lexer = Lexer::at(data, 0);
    let mut operands: Vec<f64> = Vec::new();
    loop {
        lexer.skip_whitespace();
        match lexer.next_token()? {
            Token::Integer(value) => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a glyph-space coordinate is far inside f64"
                )]
                operands.push(value as f64);
            }
            Token::Real(value) => operands.push(value),
            Token::Keyword(keyword) if keyword == b"d1" => {
                let [.., llx, lly, urx, ury] = operands.as_slice() else {
                    return None;
                };
                return Some([llx.min(*urx), lly.min(*ury), llx.max(*urx), lly.max(*ury)]);
            }
            _ => return None,
        }
    }
}

/// One operand read while scanning between operators.
enum Operand {
    Number(f64),
    Name(Vec<u8>),
    Str(Vec<u8>),
    Array(Vec<ArrayElement>),
    Other,
}

/// One element of a `TJ` array (§9.4.3): a shown string or a positioning adjustment.
enum ArrayElement {
    Number(f64),
    Str(Vec<u8>),
    /// A `null`, or a bracket of a nested array: the page's reader takes the array an operator
    /// has to begin after the last of them (ADR 3354).
    Null,
    /// Anything else, which neither `TJ` nor `d` admits.
    Other,
}

/// One subpath of a path object, with whether the producer closed it.
///
/// The distinction is §8.5.3.1's: a fill closes every subpath implicitly — "any subpaths that
/// are open shall be implicitly closed before being filled" — and a stroke does not, because an
/// open subpath is stroked with §8.4.3.3's caps at its two ends and a closed one with a join.
struct BuiltSubPath {
    path: kurbo::BezPath,
    closed: bool,
}

/// What state the subpath under construction is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Building {
    /// None has been begun since the last was finished.
    Nothing,
    /// One is being built and the producer has not closed it.
    Open,
    /// One is being built and an `h` or an `re` closed it.
    Closed,
}

/// A path object under construction (§8.2): §8.5.2's construction operators accumulate here until
/// a painting operator decides what becomes of it.
struct PathObject {
    /// The subpaths finished so far, in the content stream's own user space.
    subpaths: Vec<BuiltSubPath>,
    /// The subpath still being built, finished by `h`, `re`, a fresh `m`, or the painting
    /// operator.
    current: kurbo::BezPath,
    /// What state the subpath under construction is in.
    building: Building,
    /// §8.5.2's current point: the end of the last segment, which `v` uses as its first control
    /// point, or the closed subpath's own start after an `h` or an `re`, which is where a segment
    /// appended then begins the next subpath (§8.5.2.1). `None` before the path has one.
    current_point: Option<kurbo::Point>,
    /// Where the subpath last begun starts, which `h` makes the current point.
    subpath_start: kurbo::Point,
    /// Every point named so far, in the display list's space — the box the region is tested
    /// against. A curve contributes its control points, which contain the curve, so the box
    /// over-approximates and never misses a region.
    bbox: Option<[f32; 4]>,
    /// §8.5.4's `W` or `W*`, where it made this path the clipping boundary as well as a mark.
    clips: Option<&'static str>,
    /// The producer's own bytes for the whole path object, up to its painting operator.
    ///
    /// What a boundary no region cuts is re-stated from when the marks are cut away from under it,
    /// so that not one coordinate of it is re-derived (§8.5.4, ADR 1248), and what a read-back walk hands
    /// to the second reading of the path (`paths_again`). Taken at the painting operator because
    /// that is where the path is whole, and only for a path one of the two asks for.
    bytes: Option<Vec<u8>>,
    /// Whether an operator that is not path construction ran while the path was open, so the
    /// byte range between the first operand and the painting operator is not the path's alone.
    interrupted: bool,
    /// Where the path's first operand starts, which is where a cut's replacement begins.
    start: usize,
    /// The transform in force when the path was begun; `interrupted` is what proves it is still
    /// the one in force at the painting operator.
    ctm: Transform,
}

impl PathObject {
    fn new(start: usize, ctm: Transform) -> Self {
        Self {
            subpaths: Vec::new(),
            current: kurbo::BezPath::new(),
            building: Building::Nothing,
            current_point: None,
            subpath_start: kurbo::Point::ZERO,
            bbox: None,
            clips: None,
            bytes: None,
            interrupted: false,
            start,
            ctm,
        }
    }

    /// Notes one user-space point in the device-space box, without adding to the geometry.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a content-stream path coordinate is far inside f32"
    )]
    fn mark(&mut self, x: f64, y: f64) {
        let point = self.ctm.apply(Point::new(x as f32, y as f32));
        let bbox = self
            .bbox
            .get_or_insert([point.x, point.y, point.x, point.y]);
        bbox[0] = bbox[0].min(point.x);
        bbox[1] = bbox[1].min(point.y);
        bbox[2] = bbox[2].max(point.x);
        bbox[3] = bbox[3].max(point.y);
    }

    /// Begins a new subpath at a point, finishing whatever was being built.
    fn begin(&mut self, x: f64, y: f64) {
        self.finish();
        self.current.move_to(kurbo::Point::new(x, y));
        self.building = Building::Open;
        self.current_point = Some(kurbo::Point::new(x, y));
        self.subpath_start = kurbo::Point::new(x, y);
        self.mark(x, y);
    }

    /// Readies the path for a segment, and says whether it has the current point one starts at.
    ///
    /// §8.5.2.1's Table 58 says of `h`: "Appending another segment to the current path shall begin
    /// a new subpath, even if the new segment begins at the endpoint reached by the h operation."
    /// So after an `h` or an `re` the next subpath begins where the closed one did.
    fn continues(&mut self) -> bool {
        if self.building != Building::Nothing {
            return true;
        }
        match self.current_point {
            Some(point) => {
                self.begin(point.x, point.y);
                true
            }
            None => false,
        }
    }

    /// Appends a straight segment.
    ///
    /// One stated before the path has a current point has nowhere to start and paints nothing
    /// (§8.5.2.1); its point is still noted, so that a region over it takes its operands.
    fn line(&mut self, x: f64, y: f64) {
        if self.continues() {
            self.current.line_to(kurbo::Point::new(x, y));
            self.current_point = Some(kurbo::Point::new(x, y));
        }
        self.mark(x, y);
    }

    /// Appends a §8.5.2.2 cubic Bézier by its three remaining control points.
    ///
    /// Every control point is marked as well as drawn, so the device-space box covers the curve's
    /// control polygon — which contains the curve — and a curve near the region is never missed.
    /// One with no current point is noted and not drawn, as [`Self::line`]'s is.
    fn curve(&mut self, one: kurbo::Point, two: kurbo::Point, three: kurbo::Point) {
        if self.continues() {
            self.current.curve_to(one, two, three);
            self.current_point = Some(three);
        }
        for point in [one, two, three] {
            self.mark(point.x, point.y);
        }
    }

    /// `re` (§8.5.2.1): a complete rectangular subpath, which closes itself.
    fn rectangle(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.finish();
        self.current.move_to(kurbo::Point::new(x, y));
        self.current.line_to(kurbo::Point::new(x + width, y));
        self.current
            .line_to(kurbo::Point::new(x + width, y + height));
        self.current.line_to(kurbo::Point::new(x, y + height));
        self.current.close_path();
        self.building = Building::Closed;
        for corner in [
            (x, y),
            (x + width, y),
            (x + width, y + height),
            (x, y + height),
        ] {
            self.mark(corner.0, corner.1);
        }
        self.subpath_start = kurbo::Point::new(x, y);
        self.current_point = Some(self.subpath_start);
        self.finish();
    }

    /// `h` (§8.5.2.1): closes the subpath under construction, whose start is the current point
    /// the next segment begins at.
    fn close(&mut self) {
        if self.building != Building::Nothing {
            self.current.close_path();
            self.building = Building::Closed;
            self.current_point = Some(self.subpath_start);
            self.finish();
        }
    }

    /// Finishes the subpath under construction, if it has one, and starts a fresh one.
    fn finish(&mut self) {
        if self.building != Building::Nothing {
            self.subpaths.push(BuiltSubPath {
                path: std::mem::take(&mut self.current),
                closed: self.building == Building::Closed,
            });
        }
        self.current = kurbo::BezPath::new();
        self.building = Building::Nothing;
    }

    /// The subpaths as §8.5.3.1's fill sees them: "any subpaths that are open shall be
    /// implicitly closed before being filled".
    fn filled_rings(&self) -> Vec<paths::SubPath> {
        self.subpaths
            .iter()
            .map(|subpath| {
                let mut ring = subpath.path.clone();
                if !subpath.closed {
                    ring.close_path();
                }
                ring
            })
            .collect()
    }

    /// The whole path as §8.5.3.2's stroke sees it, with `closes` applying §8.5.3.1's `s` — "the
    /// same effect as the sequence h S", which closes the *current* subpath and so the last one.
    fn stroked_path(&self, closes: bool) -> kurbo::BezPath {
        let mut out = kurbo::BezPath::new();
        let last = self.subpaths.len().saturating_sub(1);
        for (index, subpath) in self.subpaths.iter().enumerate() {
            out.extend(subpath.path.elements().iter().copied());
            if !subpath.closed && closes && index == last {
                out.close_path();
            }
        }
        out
    }
}

/// The per-stream state [`Walk::run_form`] sets aside while it walks a form's own content.
///
/// A form inherits the graphics state, the text state in it, and `Do` puts the caller's back
/// after it (§8.10.1), so both are held here for that. The edits are here because each belongs to
/// the byte string it indexes, and a form's stream is not the page's.
struct Frame {
    edits: Vec<(usize, usize, Vec<u8>)>,
    /// What the enclosing stream said of places so far ([`positions`]).
    positions: positions::Positions,
    resources: InForce,
    path: Option<PathObject>,
    /// The enclosing stream's state at the operator that entered the form.
    state: Saved,
    /// What the enclosing stream's own `q`s had saved.
    saved: Vec<Saved>,
    /// The `/ExtGState` entry the enclosing stream's last `gs` named ([`Walk::current_state`]):
    /// a mask group's own `gs` is not the one that established the mask.
    current_state: Option<Object>,
    added_states: Vec<(Vec<u8>, Dictionary)>,
    added_forms: AddedForms,
    added_images: AddedImages,
    added_overrides: Overrides,
    added_masks: AddedMasks,
    /// The enclosing stream's own draws outside every region ([`Walk::drawn_outside`]).
    drawn_outside: located::DrawnOutside,
    stream_base: Transform,
    /// The enclosing stream's own starting state ([`Walk::stream_graphics`]).
    stream_graphics: GraphicsState,
    /// The enclosing stream's resource scope ([`Walk::scope`]).
    scope: u64,
}

/// The resource dictionary a stream's names resolve in (§7.8.3), and whose it is.
#[derive(Clone)]
struct InForce {
    /// The dictionary.
    names: Dictionary,
    /// Whose it is.
    held: Held,
}

/// Whose a resource dictionary is, which decides what may be replaced through it.
#[derive(Clone, Copy)]
struct Held {
    /// Whether it is the page's: the page's own content, or a form that states none.
    of_page: bool,
    /// Whether only the stream now running names it: written directly in the page or the form, or
    /// an object referred to once. A dictionary the page inherits is an ancestor's (§7.7.3.4), and
    /// one two streams name is both's, so what it holds is not the redacted page's to replace.
    private: bool,
}

/// What a `q` saves and its `Q` restores (§8.4.2): the transform, the line, colour and clip
/// parameters, and the text state, which Table 51 counts among the graphics state's.
struct Saved {
    ctm: Transform,
    graphics: GraphicsState,
    text: TextState,
    /// Which text object the `q` ran in, if any. §9.4.1's two matrices do not outlive a text
    /// object, so a `Q` puts the text matrix back only inside the one whose `q` saved it.
    text_object: Option<u64>,
}

/// Byte-range edits to one content stream: start, end, and the bytes that replace the range.
type Edits = Vec<(usize, usize, Vec<u8>)>;

/// Graphics state parameter dictionaries a stream's edits name, each under the resource name it
/// is added with.
type AddedStates = Vec<(Vec<u8>, Dictionary)>;

/// Form `XObject` copies a stream's edits name, each under the resource name it is added with and
/// as an index into the page's recorded form edits (ADR 1363).
type AddedForms = Vec<(Vec<u8>, usize)>;

/// Image `XObject` copies a stream's edits name, each under the resource name it is added with: the
/// image, and which of its copies ([`placements`]).
type AddedImages = Vec<(Vec<u8>, ObjectId, usize)>;

/// Resource entries a stream's resources give a replacement for: the category and name, and which
/// destruction replaces it ([`located`], ADR 1363).
type Overrides = Vec<(located::Category, Vec<u8>, located::Key)>;

/// Graphics state parameter dictionaries a stream's edits name that establish a soft mask whose
/// group is a copy of its own: the new name, the producer's `/ExtGState` entry it restates, and
/// the index of the group's copy among the page's recorded form edits (ADR 1363).
type AddedMasks = Vec<(Vec<u8>, Object, usize)>;

/// How the walk came to be running a form's content stream.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entered {
    /// Drawn with `Do` (§8.10.1), inheriting the graphics state: where the operator's name
    /// operand begins and where the operator ends, which a placement given its own copy of the
    /// form rewrites (ADR 1363).
    Drawn {
        /// Where the `Do`'s name operand begins in the enclosing stream.
        name_start: usize,
        /// Where the `Do` operator ends.
        do_end: usize,
    },
    /// Evaluated as a soft mask's transparency group (§11.6.5.1), from the initial state: where
    /// the `gs` that established it begins its name operand and where it ends, which a placement
    /// given its own copy of the group rewrites (ADR 1363).
    MaskGroup {
        /// Where the `gs`'s name operand begins in the enclosing stream.
        name_start: usize,
        /// Where the `gs` operator ends.
        gs_end: usize,
    },
}

/// §9.3's text state as far as the walk tracks it, with the text matrix's linear part.
#[derive(Clone)]
struct TextState {
    linear: Transform,
    size: f32,
    horizontal: f32,
    char_spacing: f32,
    word_spacing: f32,
    codes: Option<Codes>,
    font: Option<ObjectId>,
    mode: f64,
}

impl Default for TextState {
    /// The initial values §9.3 gives the parameters of Table 102: no font, a size of zero,
    /// horizontal scaling of 100 per cent, no spacing.
    fn default() -> Self {
        Self {
            linear: Transform::IDENTITY,
            size: 0.0,
            horizontal: 1.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            codes: None,
            font: None,
            mode: 0.0,
        }
    }
}

/// The parts of §8.4's graphics state a cut of a §8.5.3.2 stroke needs, and nothing else.
///
/// Three groups, each for one question the cut has to answer:
///
/// - **§8.4.3's line parameters** decide the outline the stroke marks: `w`, `J`, `j`, `M` and
///   `d`, together with the `/LW`, `/LC`, `/LJ`, `/ML` and `/D` an `ExtGState` may state.
/// - **§8.6.8's stroking colour** decides what the outline is painted with. The cut writes the
///   surviving outline back as a *fill*, because §8.5.3.2's marks are the region the outline
///   encloses and `f` is the operator that paints one — so the fill has to be given the stroking
///   colour, which is done by replaying the producer's own colour operands under the
///   corresponding non-stroking operator of Table 74. What is held is the operand **bytes** the
///   file wrote, so no number is reformatted and no colour is reinterpreted.
/// - **§11.6.4.4's two constant alphas**, because a fill takes `/ca` where a stroke takes `/CA`.
///   Where an `ExtGState` has made them differ the substitution would change what is drawn,
///   the page is refused instead.
///
/// Saved and restored by `q` and `Q` (§8.4.2), like the transform beside it. ADR 1236.
#[derive(Clone, Debug)]
struct GraphicsState {
    /// §8.4.3.2's line width, "in user space units". Table 51's initial value is 1.0.
    width: f64,
    /// §8.4.3.3's line cap style, Table 52: 0 butt, 1 round, 2 projecting square.
    cap: i64,
    /// §8.4.3.4's line join style, Table 53: 0 miter, 1 round, 2 bevel.
    join: i64,
    /// §8.4.3.5's miter limit, whose initial value Table 51 gives as 10.0.
    miter_limit: f64,
    /// §8.4.3.6's dash array, in user space units; empty is the solid line Table 51 starts with.
    dashes: Vec<f64>,
    /// §8.4.3.6's dash phase.
    dash_phase: f64,
    /// The operand bytes of the last `CS`, to be replayed as `cs`, where one has run.
    space: Option<Vec<u8>>,
    /// The operand bytes of the last `SC`, `SCN`, `G`, `RG` or `K`, with the non-stroking
    /// operator of Table 74 they are replayed under.
    value: Option<(Vec<u8>, &'static str)>,
    /// The bytes of the last `cs`, and those of the last operator that set a non-stroking colour in the
    /// space it named or in one of its own, as the content has them. They stay where a fill goes
    /// ([`kept`]).
    fill_colour: [Vec<u8>; 2],
    /// §11.6.4.4's `/CA`, the stroking alpha constant. Table 58's initial value is 1.0.
    stroking_alpha: f64,
    /// §11.6.4.4's `/ca`, the non-stroking alpha constant.
    fill_alpha: f64,
    /// Table 51's overprint parameter for stroking, set by Table 58's `/OP`.
    stroke_overprint: bool,
    /// The same for every other painting operation, set by `/op` — or by `/OP` where the same
    /// dictionary states no `/op`.
    fill_overprint: bool,
    /// Table 51's current blend mode, as Table 58's `/BM` stated it; `None` is `Normal`.
    blend: Option<Object>,
    /// Whether a soft mask is in force (§11.6.4.3).
    soft_masked: bool,
    /// The pattern the non-stroking colour names, where `scn` named one (§8.7.2).
    fill_pattern: Option<selected::Selected>,
    /// The pattern the stroking colour names, where `SCN` named one.
    stroke_pattern: Option<selected::Selected>,
    /// The `/ColorSpace` resource the stroking colour rests on ([`selected::space_asked`]), and
    /// what the resources in force where it was set hold under that name.
    stroke_space: Option<(Vec<u8>, Option<Object>)>,
    /// A box in the display list's space enclosing §8.5.4's current clipping path, or `None`
    /// while nothing has clipped the page.
    ///
    /// Each `W` or `W*` narrows it to the box of the path it intersects the clip with, which
    /// contains that path, so the box only ever over-states the clip — the direction that tests
    /// more marks against the region, never fewer. What `sh` paints is bounded by it (ADR 1351).
    clip: Option<[f32; 4]>,
    /// A box in the same space that the clip is certain to let through whole, [`Self::clip`]'s
    /// opposite: `None` while nothing has clipped the page, and a box of no extent where a clip is
    /// no rectangle ([`certain`]).
    certain_clip: Option<[f32; 4]>,
}

impl Default for GraphicsState {
    /// Table 51's initial values, which are what a content stream starts with (§8.4.1).
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: 0,
            join: 0,
            miter_limit: 10.0,
            dashes: Vec::new(),
            dash_phase: 0.0,
            space: None,
            value: None,
            fill_colour: [Vec::new(), Vec::new()],
            stroking_alpha: 1.0,
            fill_alpha: 1.0,
            stroke_overprint: false,
            fill_overprint: false,
            blend: None,
            soft_masked: false,
            fill_pattern: None,
            stroke_pattern: None,
            stroke_space: None,
            clip: None,
            certain_clip: None,
        }
    }
}

impl GraphicsState {
    /// How far past a path's own control points its marks reach when it is stroked in this
    /// state: the furthest of a mitred join, a projecting cap's corner and half the width.
    ///
    /// Half the line width by §8.4.3.2, and a miter join reaches further: §8.4.3.5 makes the limit
    /// "the maximum length of a miter as a ratio of the line width", so the limit times half the
    /// width bounds every join. §8.4.3.3's projecting square cap goes on past the endpoint for half
    /// the width and is squared off, so its corners lie half the width times the square root of two
    /// from the endpoint. Used to widen the box the region is tested against, so that a centre line
    /// outside the region whose *stroke* reaches in is not missed.
    fn stroke_reach(&self) -> f64 {
        let cap: f64 = if self.cap == 2 {
            std::f64::consts::SQRT_2
        } else {
            1.0
        };
        self.width / 2.0 * self.miter_limit.max(cap)
    }

    /// One of §8.4.3's line parameters, which decide the outline a stroke marks.
    fn set_line_parameter(&mut self, keyword: &[u8], value: f64) {
        match keyword {
            b"w" => self.width = value,
            b"J" => self.cap = style_code(value),
            b"j" => self.join = style_code(value),
            b"M" => self.miter_limit = value,
            _ => {}
        }
    }

    /// The `kurbo` style that expands this state's stroke into the outline §8.5.3.2 marks.
    fn stroke_style(&self) -> kurbo::Stroke {
        kurbo::Stroke::new(self.width)
            .with_caps(match self.cap {
                1 => kurbo::Cap::Round,
                2 => kurbo::Cap::Square,
                _ => kurbo::Cap::Butt,
            })
            .with_join(match self.join {
                1 => kurbo::Join::Round,
                2 => kurbo::Join::Bevel,
                _ => kurbo::Join::Miter,
            })
            // §8.4.3.5 defines the limit as a ratio of at least 1; a smaller value from a
            // malformed file behaves as the smallest legal one.
            .with_miter_limit(self.miter_limit.max(1.0))
            .with_dashes(self.dash_phase, self.dashes.iter().copied())
    }

    /// The operators that give a fill this state's **stroking** colour.
    ///
    /// Table 74 pairs each stroking operator with the non-stroking one that sets the same thing,
    /// and the operands written are the file's own bytes rather than numbers this program
    /// re-formatted. A `CS` with no `SC` or `SCN` after it is enough on its own: §8.6.8 has that
    /// operator "set the colour to its initial value" for the space it names, and `cs` sets the
    /// same initial value for the same space.
    ///
    /// Where no `CS` has run, the stroking space is Table 51's initial one, `DeviceGray` for both
    /// colour spaces, which the non-stroking space need not still be, so it
    /// is stated before an `SC` or `SCN` is replayed. Where no stroking colour operator has run at
    /// all, the colour is that space's initial black, which `0 g` states (ADR 1351).
    fn non_stroking_colour(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(space) = &self.space {
            out.extend_from_slice(space);
            out.extend_from_slice(b" cs\n");
        } else if self.value.is_none() {
            out.extend_from_slice(b"0 g\n");
        } else if matches!(&self.value, Some((_, "sc" | "scn"))) {
            out.extend_from_slice(b"/DeviceGray cs\n");
        }
        if let Some((operands, operator)) = &self.value {
            out.extend_from_slice(operands);
            out.push(b' ');
            out.extend_from_slice(operator.as_bytes());
            out.push(b'\n');
        }
        out
    }

    /// Records the operator `keyword`, with `operands` as they are written, where it sets the
    /// non-stroking colour (§8.6.8, Table 74).
    fn record_fill_colour(&mut self, keyword: &[u8], operands: &[u8]) {
        let written = || [operands, b" ", keyword].concat();
        match keyword {
            b"cs" => self.fill_colour = [written(), Vec::new()],
            b"sc" | b"scn" => self.fill_colour[1] = written(),
            b"g" | b"rg" | b"k" => self.fill_colour = [Vec::new(), written()],
            _ => {}
        }
    }

    /// The non-stroking colour in force as the content states it.
    fn fill_look(&self) -> Vec<u8> {
        self.fill_colour.concat()
    }

    /// Records one stroking colour operator's operands under the non-stroking operator that sets
    /// the same thing (§8.6.8, Table 74).
    ///
    /// `G`, `RG` and `K` name a device colour space as well as a colour, so they clear whatever
    /// `CS` had stated; `SC` and `SCN` set a colour inside the space `CS` named and leave it.
    fn record_colour(&mut self, keyword: &[u8], operands: Vec<u8>) {
        match keyword {
            b"CS" => {
                self.space = Some(operands);
                self.value = None;
            }
            b"SC" => self.value = Some((operands, "sc")),
            b"SCN" => self.value = Some((operands, "scn")),
            b"G" => {
                self.space = None;
                self.value = Some((operands, "g"));
            }
            b"RG" => {
                self.space = None;
                self.value = Some((operands, "rg"));
            }
            b"K" => {
                self.space = None;
                self.value = Some((operands, "k"));
            }
            _ => {}
        }
    }
}

impl GraphicsState {
    /// Gives the recorded stroking colour, which `SCN` set to a pattern, the pattern's new name.
    fn rename_stroke_pattern(&mut self, name: &[u8]) {
        if let Some((operands, _)) = &mut self.value {
            // The name is the last operand, and no `/` stands inside one (§7.3.5).
            let start = operands.iter().rposition(|byte| *byte == b'/');
            operands.truncate(start.unwrap_or(operands.len()));
            operands.push(b'/');
            operands.extend_from_slice(name);
        }
    }
}

/// Whether an operator sets §8.6.8's **stroking** colour, which the cut of a stroke replays.
fn is_stroking_colour_operator(keyword: &[u8]) -> bool {
    matches!(keyword, b"CS" | b"SC" | b"SCN" | b"G" | b"RG" | b"K")
}

/// Whether this keyword is one of §8.5.3's path-painting operators (Table 59, Table 60's `n`).
///
/// What terminates a path object, which is where the path is whole: §8.5.4 lets the clipping
/// operator appear anywhere before it, so this is the position the boundary's bytes are taken at.
fn is_painting_operator(keyword: &[u8]) -> bool {
    matches!(
        keyword,
        b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*" | b"n"
    )
}

/// Whether an operator belongs inside a path object (§8.2): §8.5.2's construction operators,
/// §8.5.4's clip operators, and the painting operators that end one.
fn is_path_operator(keyword: &[u8]) -> bool {
    matches!(
        keyword,
        b"m" | b"l"
            | b"c"
            | b"v"
            | b"y"
            | b"re"
            | b"h"
            | b"W"
            | b"W*"
            | b"f"
            | b"F"
            | b"f*"
            | b"S"
            | b"s"
            | b"B"
            | b"B*"
            | b"b"
            | b"b*"
            | b"n"
    )
}

/// How far, in the display list's units, the outline a stroke is cut as may depart from the arc
/// §8.4.3.3's round cap, §8.4.3.4's round join or the offset of a §8.5.2.2 curve describes.
///
/// A path can state no circle — "\[c]urved path segments shall be specified as cubic Bézier
/// curves" — so the outline written back for a round cap is cubics fitted to it, and this is the
/// fitting's bound. A hundredth of [`paths::REGION_PAD`]: at a magnification where the widening
/// the cut already takes past the quad covers one device pixel, the approximation covers a
/// hundredth of one, below the eight-bit step any backend resolves, and it is the same order as
/// the §7.3.3 single-precision reading [`paths::Cut::margin_holds`] already allows a processor
/// to hold the producer's own coordinates at. It decides fidelity only: the cut is exact on the
/// fitted outline, so nothing it writes can lie inside the region whatever this is. Carried into
/// the path's own user space by the mapping's norm, since `kurbo::stroke` works there. A straight
/// segment's outline is closed form and this bounds nothing on it. ADRs 1236, 1324.
const ARC_TOLERANCE: f64 = paths::REGION_PAD / 100.0;

/// Tables 52 and 53 each state three integer codes for a line style.
///
/// A value outside them is a malformed file and takes code 0 — butt caps and miter joins, which
/// is the initial value Table 51 gives both.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Table 52 and Table 53 state the codes 0, 1 and 2; everything else falls to 0"
)]
fn style_code(value: f64) -> i64 {
    match value as i64 {
        code @ (1 | 2) => code,
        _ => 0,
    }
}

/// One expanded outline split into the closed subpaths a cut takes one at a time.
///
/// `kurbo::stroke` returns every contour of the outline in one path, each begun by a `MoveTo`;
/// the cut's Sutherland–Hodgman construction is stated per subpath, so they are separated here.
fn split_subpaths(outline: &kurbo::BezPath) -> Vec<paths::SubPath> {
    let mut out: Vec<paths::SubPath> = Vec::new();
    for element in outline.elements() {
        if matches!(element, kurbo::PathEl::MoveTo(_)) {
            out.push(kurbo::BezPath::new());
        }
        if let Some(current) = out.last_mut() {
            current.push(*element);
        }
    }
    for subpath in &mut out {
        if !matches!(subpath.elements().last(), Some(kurbo::PathEl::ClosePath)) {
            subpath.close_path();
        }
    }
    out
}

/// A path split into its subpaths as the producer stated them, open or closed, for a cut taken
/// along the path rather than over the area it encloses.
fn split_open(path: &kurbo::BezPath) -> Vec<paths::SubPath> {
    let mut out: Vec<paths::SubPath> = Vec::new();
    for element in path.elements() {
        if matches!(element, kurbo::PathEl::MoveTo(_)) {
            out.push(kurbo::BezPath::new());
        }
        if let Some(current) = out.last_mut() {
            current.push(*element);
        }
    }
    out
}

/// Whether this path object's own bytes are a cut's to replace, or the refusal by name.
///
/// Two questions, neither about the geometry: whether the byte range the replacement occupies is
/// the path's alone (§8.2's path object), and whether the path has any area in device space at
/// all (§8.3.4).
///
/// **A path that is also §8.5.4's clipping boundary is not one of them, since ADR 1248.** The
/// boundary is not a mark and a cut does not have to move it: the clause separates the two acts
/// in time — "\[a]lthough the clipping path operator appears before the painting operator, it
/// shall not alter the clipping path at the point where it appears … After the path has been
/// painted, the clipping path in the graphics state shall be set to the intersection of the
/// current clipping path and the newly constructed path" — so the marks are painted under the
/// clip that was already in force, and the boundary is set afterwards. [`Walk::paint_path`]
/// writes exactly that order back: the cut marks first, then the boundary, as the producer wrote
/// it or as the regions leave it ([`Walk::cut_clip`]), followed by `n`, which §8.5.4 says "shall cause no
/// marks to be placed on the page, but can be used with a clipping path operator to establish a
/// new clipping path".
fn admits_a_cut(path: &PathObject) -> Result<(), String> {
    if path.interrupted {
        return Err(
            "§8.2: an operator that is not path construction ran inside the path object meeting \
             the region, so the bytes the cut would replace are not the path's alone; the page \
             is refused"
                .to_owned(),
        );
    }
    if path.ctm.determinant() == 0.0 {
        return Err(
            "§8.3.4: the transform in force where a painted path meets the region is singular, \
             so the path has no area in device space to cut; the page is refused"
                .to_owned(),
        );
    }
    Ok(())
}

/// One set of subpaths cut to the complement of every region, or the refusal by name.
fn cut_to_complement(
    subpaths: &[paths::SubPath],
    regions: &[[f64; 4]],
    to_display: paths::Mapping,
) -> Result<Vec<paths::SubPath>, String> {
    let cut = paths::subtract(subpaths, regions, to_display).ok_or_else(|| {
        "§12.5.6.23: cutting a painted path against these regions exceeds this build's bound on \
         the surviving pieces; the page is refused rather than truncated"
            .to_owned()
    })?;
    if !cut.margin_holds() {
        return Err(
            "§7.3.3: a coordinate of the cut path is large enough that writing it back and \
             reading it as a single-precision real could move the cut edge inside the region; \
             the page is refused rather than leave a sliver of the removed marks"
                .to_owned(),
        );
    }
    Ok(cut.polygons)
}

/// The transform as the double-precision mapping [`paths`] takes its decisions in.
fn mapping(transform: Transform) -> paths::Mapping {
    paths::Mapping {
        a: f64::from(transform.a),
        b: f64::from(transform.b),
        c: f64::from(transform.c),
        d: f64::from(transform.d),
        e: f64::from(transform.e),
        f: f64::from(transform.f),
    }
}

/// The content-stream walk: it enumerates codes in the interpreter's order, tests each placed
/// quadrilateral against the region, and edits the bytes.
struct Walk<'a> {
    document: &'a Document,
    page: &'a Page,
    /// The resource dictionary the stream now running resolves its names in — the page's, or a
    /// form's own where it states one (§7.8.3, §8.10.1, ADR 0255).
    resources: Dictionary,
    /// Whose [`Self::resources`] are.
    resources_held: Held,
    /// One quadrilateral per code the interpreter placed, in content order — copied out of the
    /// interpretation because the walk indexes them and nothing else keeps them alive.
    quads: Vec<[f32; 8]>,
    regions: Arc<[[f32; 4]]>,
    ctm: Transform,
    text_linear: Transform,
    /// The text object now open, by its number in [`Self::text_objects`]'s count (§9.4.1).
    text_object: Option<u64>,
    /// How many text objects the walk has begun.
    text_objects: u64,
    font_size: f32,
    horizontal: f32,
    char_spacing: f32,
    word_spacing: f32,
    /// How the current font's codes are split and where they mark, from the last `Tf`.
    codes: Option<Codes>,
    /// The font object the last `Tf` named, where its `/Font` entry is a reference.
    font: Option<ObjectId>,
    /// §9.3.6's text rendering mode, from the last `Tr`.
    text_mode: f64,
    /// The fonts a code shown outside every region was drawn in.
    fonts_outside: HashSet<ObjectId>,
    /// The fonts a code the removal took was drawn in.
    fonts_inside: HashSet<ObjectId>,
    /// Graphics state dictionaries this stream's edits name and its resources must gain: the
    /// stroking alpha and overprint a surviving outline is filled under ([`Walk::restate_stroke`]).
    added_states: Vec<(Vec<u8>, Dictionary)>,
    /// The path object under construction (§8.5.2), or `None` between path objects.
    path: Option<PathObject>,
    /// §8.4's graphics state, as far as cutting a §8.5.3.2 stroke needs it.
    graphics: GraphicsState,
    /// What `q` saved and `Q` restores (§8.4.2).
    saved: Vec<Saved>,
    code_index: usize,
    removed: usize,
    edits: Vec<(usize, usize, Vec<u8>)>,
    /// What the stream now running says of places so far.
    positions: positions::Positions,
    /// How many times each object number is referenced across the document — the single-referrer
    /// guard on clearing a shared image (`owns`).
    counts: &'a HashMap<u32, usize>,
    /// The image `XObject` placements this page asks the removal to clear.
    clears: Vec<ImageClear>,
    /// How many placements of an image the region met, those drawn alike sharing one clear.
    images_cut: usize,
    /// Each image already read to be cleared ([`images::Read`]).
    images_read: Vec<images::Read>,
    /// How many times an image was read rather than found in [`Self::images_read`].
    image_readings: usize,
    /// Whether each image whose samples were asked for it shows no more than its own place, by its
    /// object and the components of a sample.
    plain_images: HashMap<(ObjectId, usize), bool>,
    /// How many inline images this page has spliced (§8.9.7), for the destroyed-image count.
    inline_cleared: usize,
    /// How many painted paths this page cut against the region (§8.5, §12.5.6.23).
    paths_cut: usize,
    /// The form `XObject`s whose own content the removal edited.
    form_edits: Vec<FormEdit>,
    /// The forms whose content streams are on this walk's stack, so a form that draws itself is
    /// refused rather than followed for ever.
    forms_open: Vec<ObjectId>,
    /// How many forms on that stack are shared. An object reached only through a form another
    /// page also draws is that page's too, whatever its own reference count says, so nothing
    /// inside one may be replaced in place.
    inside_shared: usize,
    /// The most samples a `JPXDecode` image is decoded to at full resolution
    /// ([`RedactPlan::image_samples`]).
    image_samples: u64,
    /// The nested content streams a Type 3 glyph's measuring may enter (`Budget::form_entries`).
    form_entries: Option<u64>,
    /// Whether this walk reads a written file back (`verify`) rather than plans a removal: the
    /// stream walked stops before the `/RO` forms drawn over the region, whose codes the
    /// interpreter placed after it; a shading's located data is not asked for again, because the
    /// cut that destroyed it is rewritten by every walk; and an inline image counts as still held
    /// only where its splice would change it.
    reading_back: bool,
    /// How many inline images meeting the region a read-back walk would splice differently from
    /// how the written file holds them.
    inline_held: usize,
    /// The painted paths a read-back walk saw, for the interpreter to read again
    /// ([`paths_again::record`]).
    painted_again: Vec<u8>,
    /// Whether the stream now running is a tiling pattern's cell, whose own paths may stay under
    /// the region where a tile outside it shows them (`tiling`).
    in_cell: bool,
    /// What each placement asked, which the next walk is planned from (ADR 1363, ADR 10450).
    seen: placements::Seen,
    /// How each placement of what placements disagree on is written: empty on the first walk of a
    /// page.
    plan: placements::Plan,
    /// How many placements of each split form this walk has reached.
    placements: HashMap<ObjectId, usize>,
    /// The same of each image.
    image_placements: HashMap<ObjectId, usize>,
    /// Which recorded form edit each copy of a split form became.
    copies: HashMap<(ObjectId, usize), usize>,
    /// Form copies this stream's edits name and its resources must gain.
    added_forms: AddedForms,
    /// Image copies the same way.
    added_images: AddedImages,
    /// Every shading or pattern entry whose located data some placement asked destroyed.
    located: Vec<(located::Key, located::Request)>,
    /// The entries of this stream's resources those destructions replace.
    added_overrides: Overrides,
    /// The shading and pattern entries this stream drew outside every region.
    drawn_outside: located::DrawnOutside,
    /// The same for every stream of the page that resolves its names in the page's resources: the
    /// page's own content and each form or cell that states no `/Resources` (§7.8.3).
    page_names_outside: located::DrawnOutside,
    /// The entries some stream of the page still names as the producer wrote them, a draw outside
    /// every region showing them.
    still_shown: HashSet<located::Key>,
    /// [`Names::missed_forms`].
    missed_forms: HashSet<ObjectId>,
    /// [`Names::missed_images`], of every image the page draws clear of the region.
    missed_images: HashSet<ObjectId>,
    /// [`Names::left`].
    left: kept::Left,
    /// At which tiles the page's marks show each tiling pattern's cell ([`tiling`]).
    cells_shown: HashMap<ObjectId, tiling::CellShown>,
    /// The patterns whose cell had an image cleared in place.
    cells_cleared: BTreeSet<ObjectId>,
    /// The transparency groups the edits draw, each once ([`located::Key::Group`]).
    groups: Vec<located::Built>,
    /// Graphics states naming a copy of a soft mask's group, which this stream's resources gain.
    added_masks: AddedMasks,
    /// The `/ExtGState` entry the last `gs` named, which a soft mask's group copy is restated from.
    current_state: Option<Object>,
    /// The transform the stream now running began under — the page's base transform, or a form's
    /// matrix at its `Do` — which a pattern's `/Matrix` is stated against (§8.7.3.1).
    stream_base: Transform,
    /// The line, colour and clip parameters the stream now running began with, which are what a
    /// tiling pattern's cell it paints with starts from (§8.7.3.1).
    stream_graphics: GraphicsState,
    /// The marked-content sequences open now, innermost last (`marked`, §14.6).
    sequences: Vec<marked::Open>,
    /// How many of [`Self::sequences`] the stream now running did not open.
    sequence_floor: usize,
    /// Each sequence with an `/MCID` the removal reached (§14.7.5.2).
    reached: Vec<marked::Reached>,
    /// How many inline property lists lost their describing entries (§14.9).
    described: usize,
    /// Each sequence tagged `/AF` the removal reached, with the files it names (§14.13.5).
    associated: Vec<String>,
    /// The index in the interpreter's text layer of each code the removal took.
    removed_codes: Vec<usize>,
    /// How many marks other than glyphs the content painted: each path painted, each shading,
    /// each image, inline or an `XObject` (`marked`, ADR 4429).
    painted: usize,
    /// How many of [`Self::painted`] the removal took whole: a path no piece of which survives
    /// the cut (its replacement then holds no marks), and an image every sample of which the
    /// region destroys.
    painted_gone: usize,
    /// What this walk has charged against [`MAX_WALKED`]: every content stream it entered, the
    /// page's, a form's or a tiling cell's, at its length and [`ENTRY_CHARGE`] (ADR 6056), each
    /// image read and cut ([`Walk::charge_samples`]) and each glyph's box read or measured
    /// ([`Type3Marks::glyph_box`]).
    walked: u64,
    /// How each font this walk selected reads its codes, read once per font (review 2500's
    /// W15, ADR 8830): a content stream may select the same font at every `Tf`, and reading a
    /// composite font's `CMap` again at each is a parse per operator.
    fonts_read: HashMap<text::FontKey, Codes>,
    /// How many times a font's codes were read rather than found in [`Self::fonts_read`].
    font_readings: usize,
    /// Which resource dictionary the current stream's names resolve in: 0 for the page's, and a
    /// new number at every frame entered, so a font written directly in a resource dictionary is
    /// remembered only where that dictionary is the one in force.
    scope: u64,
    /// How many frames this walk has entered, the source of [`Self::scope`]'s numbers.
    scopes_entered: u64,
    /// What marks asked of patterns selected in a stream the walk is not back in yet
    /// ([`selected`]).
    deferred: Vec<selected::Deferred>,
}

/// What one walk of one page may interpret, in content bytes, each stream it enters charged its
/// length and [`ENTRY_CHARGE`] (review 2500's W05, ADR 6056).
///
/// A form's edit depends on the CTM it is drawn under, so the walk enters a form at every `Do`
/// rather than once, and a form that draws the next twice, forty deep, asks for 2^40 entries from
/// forty small streams. §8.10.1 states no bound; this is the program's, and the page it cuts is
/// refused by name rather than left with its marks.
const MAX_WALKED: u64 = 256 << 20;

/// What entering one content stream costs beyond its bytes: the frame saved, the resources
/// cloned, the sequences opened and closed. So that a short form drawn many times is not cheaper
/// than its walk is; 4 KiB makes [`MAX_WALKED`] at most 65 536 entries (ADR 6056).
const ENTRY_CHARGE: u64 = 4 << 10;

/// How many bytes of samples read, or samples tested against a region, cost one byte of content.
///
/// A content byte is lexed and its operator run; a sample is copied or mapped through one transform.
/// At 16, [`MAX_WALKED`] is 4 Gi samples, and a sample is tested against a region only where the
/// region's own block holds it, so what a page may mark is an area and not a number of marks: a
/// 600 dpi A4 picture has 35 Mi samples and an A0 one 558 Mi, so the marks may cover the first a
/// hundred times over and the second seven times (ADR 10539).
const SAMPLES_A_BYTE: u64 = 16;

/// What measuring one glyph's marks costs beyond its description: an interpretation of its own,
/// with a page, a font table and a display list. 64 KiB makes [`MAX_WALKED`] at most 4096 of them
/// (ADR 10539).
const MEASURING_CHARGE: u64 = 64 << 10;

impl<'a> Walk<'a> {
    fn new(
        document: &'a Document,
        page: &'a Page,
        interpretation: &Interpretation,
        regions: Arc<[[f32; 4]]>,
        counts: &'a HashMap<u32, usize>,
    ) -> Self {
        let in_force = page_resources(document, page, counts);
        Self {
            document,
            page,
            resources: in_force.names,
            resources_held: in_force.held,
            quads: interpretation
                .text_layer
                .iter()
                .map(|placed| placed.quad)
                .collect(),
            regions,
            ctm: base_transform(page),
            text_linear: Transform::IDENTITY,
            text_object: None,
            text_objects: 0,
            font_size: 0.0,
            horizontal: 1.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            codes: None,
            font: None,
            text_mode: 0.0,
            fonts_outside: HashSet::new(),
            fonts_inside: HashSet::new(),
            added_states: Vec::new(),
            path: None,
            graphics: GraphicsState::default(),
            saved: Vec::new(),
            code_index: 0,
            removed: 0,
            edits: Vec::new(),
            positions: positions::Positions::default(),
            counts,
            clears: Vec::new(),
            images_cut: 0,
            images_read: Vec::new(),
            image_readings: 0,
            plain_images: HashMap::new(),
            inline_cleared: 0,
            paths_cut: 0,
            form_edits: Vec::new(),
            forms_open: Vec::new(),
            inside_shared: 0,
            image_samples: ORDINARY_JPX_SAMPLES,
            form_entries: None,
            reading_back: false,
            inline_held: 0,
            painted_again: Vec::new(),
            in_cell: false,
            seen: placements::Seen::default(),
            plan: placements::Plan::default(),
            placements: HashMap::new(),
            image_placements: HashMap::new(),
            copies: HashMap::new(),
            added_forms: Vec::new(),
            added_images: Vec::new(),
            located: Vec::new(),
            added_overrides: Vec::new(),
            drawn_outside: HashSet::new(),
            page_names_outside: HashSet::new(),
            still_shown: HashSet::new(),
            missed_forms: HashSet::new(),
            missed_images: HashSet::new(),
            left: kept::Left::default(),
            cells_shown: HashMap::new(),
            cells_cleared: BTreeSet::new(),
            groups: Vec::new(),
            added_masks: Vec::new(),
            current_state: None,
            stream_base: base_transform(page),
            stream_graphics: GraphicsState::default(),
            sequences: Vec::new(),
            sequence_floor: 0,
            reached: Vec::new(),
            described: 0,
            associated: Vec::new(),
            removed_codes: Vec::new(),
            painted: 0,
            painted_gone: 0,
            walked: 0,
            fonts_read: HashMap::new(),
            font_readings: 0,
            scope: 0,
            scopes_entered: 0,
            deferred: Vec::new(),
        }
    }

    /// Walks the page's content stream, returning the edited bytes, or the plan to walk it under
    /// again, or a refusal by name.
    fn run(mut self, content: &[u8]) -> Result<Walked, String> {
        self.run_stream(content)?;
        let outrun = if self.reading_back {
            self.code_index > self.quads.len()
        } else {
            self.code_index != self.quads.len()
        };
        if outrun {
            return Err(format!(
                "the content walk found {} code(s) where the interpreter placed {}; the page is \
                 refused rather than cut against a walk the interpreter does not confirm",
                self.code_index,
                self.quads.len()
            ));
        }
        self.cleared_cells_show_once()?;
        // The written file is read back for what is still there, not to be written again.
        if !self.reading_back {
            let plan = self.plan()?;
            if plan != self.plan {
                return Ok(Walked::Again(plan));
            }
        }
        self.settle_page_shadings();
        let located = self.finish_located()?;
        self.keep_what_is_drawn_unread();
        Ok(Walked::Settled(Box::new(PageEdit {
            content: apply_edits(content, self.edits.clone()),
            edits: self.edits,
            removed: self.removed,
            clears: self.clears,
            inline_images: self.inline_cleared,
            inline_held: self.inline_held,
            painted_again: self.painted_again,
            paths: self.paths_cut,
            forms: self.form_edits,
            states: self.added_states,
            reached: self.reached,
            described: self.described,
            associated: self.associated,
            removed_codes: self.removed_codes,
            fonts_only_in_region: self
                .fonts_inside
                .difference(&self.fonts_outside)
                .copied()
                .collect(),
            runs: Vec::new(),
            unshown: 0,
            names: Names {
                forms: self.added_forms,
                images: self.added_images,
                overrides: self.added_overrides,
                located,
                still_shown: self.still_shown,
                missed_forms: self.missed_forms,
                missed_images: self.missed_images,
                drawn_unread: self.seen.drawn_unread,
                left: self.left,
                masks: self.added_masks,
            },
        })))
    }

    /// Counts one reading of `content` against [`MAX_WALKED`], or refuses the page past it.
    fn charge(&mut self, content: &[u8]) -> Result<(), String> {
        self.charge_work(entry_work(content))
    }

    /// Counts `work`, in bytes of content, against [`MAX_WALKED`], or refuses the page past it.
    fn charge_work(&mut self, work: u64) -> Result<(), String> {
        self.walked = self.walked.saturating_add(work);
        if self.walked > MAX_WALKED {
            return Err(format!(
                "§8.10.1: the page's content, its forms entered and its images cut at every \
                 placement and its glyphs measured at every line width, asks this removal for more \
                 than {MAX_WALKED} bytes' worth of reading (redact/walked-content); the page is \
                 refused rather than walked for ever"
            ));
        }
        Ok(())
    }

    /// Counts `samples` read or tested against [`MAX_WALKED`], [`SAMPLES_A_BYTE`] to the byte.
    fn charge_samples(&mut self, samples: u64) -> Result<(), String> {
        self.charge_work(samples.div_ceil(SAMPLES_A_BYTE))
    }

    /// Walks one content stream — the page's, or a form's under [`Walk::run_form`] — leaving its
    /// edits in `self.edits`.
    fn run_stream(&mut self, content: &[u8]) -> Result<(), String> {
        self.charge(content)?;
        let floor = std::mem::replace(&mut self.sequence_floor, self.sequences.len());
        let walked = self.run_stream_operators(content);
        let closed = walked.and_then(|()| self.close_every_sequence());
        self.forget_positions();
        self.sequences.truncate(self.sequence_floor);
        self.sequence_floor = floor;
        closed
    }

    /// [`Walk::run_stream`]'s operators, in the order the stream states them.
    fn run_stream_operators(&mut self, content: &[u8]) -> Result<(), String> {
        let mut lexer = Lexer::at(content, 0);
        let mut operands: Vec<(Operand, usize)> = Vec::new();
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            match token {
                Token::Integer(value) => {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "a content-stream integer is a coordinate, far inside f64"
                    )]
                    operands.push((Operand::Number(value as f64), start));
                }
                Token::Real(value) => operands.push((Operand::Number(value), start)),
                Token::Name(bytes) => operands.push((Operand::Name(bytes), start)),
                Token::String(bytes) => operands.push((Operand::Str(bytes), start)),
                Token::ArrayOpen => {
                    operands.push((Operand::Array(collect_array(&mut lexer)), start));
                }
                Token::DictOpen => {
                    skip_dictionary(&mut lexer);
                    operands.push((Operand::Other, start));
                }
                Token::ArrayClose | Token::DictClose => {}
                // §7.3.2's booleans and §7.3.9's null are operands and no operators, as the
                // interpreter reads them (ADR 2759): the operands before one are not used up.
                Token::Keyword(b"true" | b"false" | b"null") => {
                    operands.push((Operand::Other, start));
                }
                Token::Keyword(keyword) => {
                    if keyword == b"BI" {
                        self.painted = self.painted.saturating_add(1);
                        self.inline_image(content, &mut lexer, start)?;
                    } else {
                        // §8.6.8's stroking colour is recorded as the **bytes** the producer
                        // wrote, because a cut stroke is painted as a fill and the fill has to
                        // be given that colour without any number being re-formatted. The
                        // operands run from the first of them to this keyword.
                        // §8.5.4's clipping operator makes the path a boundary as well as a
                        // mark, and the boundary has to survive the mark being cut out from
                        // under it. The producer's own bytes are what it is re-stated from, so
                        // that no coordinate of it is re-derived (ADR 1248). Taken at the
                        // painting operator rather than at the clipping one, because the clause
                        // only *permits* the order — "may appear after the last path
                        // construction operator" — and the boundary is "the newly constructed
                        // path", which is whole only here.
                        if is_painting_operator(keyword)
                            && let Some(path) = self.path.as_mut()
                            && (path.clips.is_some() || self.reading_back)
                            && let Some(bytes) = content.get(path.start..start)
                        {
                            path.bytes = Some(bytes.to_vec());
                        }
                        if is_stroking_colour_operator(keyword)
                            && let Some((_, from)) = operands.first()
                        {
                            let bytes = content.get(*from..start).unwrap_or_default();
                            let bytes = bytes.trim_ascii_end();
                            if !bytes.is_empty() {
                                self.graphics.record_colour(keyword, bytes.to_vec());
                            }
                        }
                        if matches!(keyword, b"cs" | b"sc" | b"scn" | b"g" | b"rg" | b"k") {
                            let from = operands.first().map_or(start, |(_, from)| *from);
                            let bytes = content.get(from..start).unwrap_or_default();
                            let bytes = bytes.trim_ascii_end();
                            self.graphics.record_fill_colour(keyword, bytes);
                        }
                        if matches!(keyword, b"BDC" | b"BMC") {
                            let own = own_operands(keyword, &operands).len();
                            self.open_sequence(content, (&operands, own), start);
                        } else if keyword == b"EMC" {
                            self.close_sequence()?;
                        }
                        if keyword == b"sh" {
                            self.painted = self.painted.saturating_add(1);
                            if let Some(path) = self.path.as_mut() {
                                path.interrupted = true;
                            }
                            self.shade(content, own_operands(keyword, &operands), start)?;
                        } else {
                            self.operator(keyword, start, &operands)?;
                        }
                    }
                    self.note_position(keyword, (start, lexer.position()), &operands);
                    operands.clear();
                }
            }
        }
        Ok(())
    }

    /// Dispatches one operator against the operands scanned before it.
    fn operator(
        &mut self,
        keyword: &[u8],
        keyword_start: usize,
        operands: &[(Operand, usize)],
    ) -> Result<(), String> {
        if !is_path_operator(keyword)
            && let Some(path) = self.path.as_mut()
        {
            path.interrupted = true;
        }
        let operands = own_operands(keyword, operands);
        match keyword {
            b"q" => {
                let state = self.state();
                self.saved.push(state);
            }
            b"Q" => {
                if let Some(mut saved) = self.saved.pop() {
                    if saved.text_object.is_none() || saved.text_object != self.text_object {
                        saved.text.linear = self.text_linear;
                    }
                    saved.text_object = self.text_object;
                    self.restore(saved);
                }
            }
            b"cm" => {
                if let Some(matrix) = matrix(&plain_numbers(operands)) {
                    self.ctm = matrix.then(self.ctm);
                }
            }
            b"BT" => {
                self.text_linear = Transform::IDENTITY;
                self.text_objects = self.text_objects.saturating_add(1);
                self.text_object = Some(self.text_objects);
            }
            b"ET" => self.text_object = None,
            b"Tm" => {
                if let Some(matrix) = matrix(&plain_numbers(operands)) {
                    self.text_linear = linear(matrix);
                }
            }
            b"Tf" => self.select_font(operands)?,
            b"Tr" => self.text_mode = plain_numbers(operands).first().copied().unwrap_or(0.0),
            b"Tz" => {
                if let Some(scale) = plain_numbers(operands).first() {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "§9.3.4 horizontal scaling is a percentage, far inside f32"
                    )]
                    {
                        self.horizontal = (*scale as f32) / 100.0;
                    }
                }
            }
            // §8.6.8's colour operators, as far as whether the colour is a pattern: a pattern is
            // named by the operand of `scn` or `SCN`, and every other colour operator replaces it.
            b"scn" | b"SCN" => self.select_pattern((keyword, keyword_start), operands),
            b"cs" | b"sc" | b"g" | b"rg" | b"k" => self.graphics.fill_pattern = None,
            b"SC" => self.graphics.stroke_pattern = None,
            b"CS" | b"G" | b"RG" | b"K" => {
                self.graphics.stroke_pattern = None;
                self.graphics.stroke_space = selected::space_asked(keyword, operands)
                    .map(|name| (name.clone(), self.named_entry("ColorSpace", &name)));
            }
            b"Tc" => self.char_spacing = first(&plain_numbers(operands)),
            b"Tw" => self.word_spacing = first(&plain_numbers(operands)),
            b"Tj" | b"'" | b"\"" | b"TJ" => {
                // §9.3.6: from the next `ET` the glyphs are the clip, and no rectangle.
                if self.adds_to_the_clip() {
                    self.graphics.certain_clip_to(None);
                }
                match keyword {
                    b"\"" => self.show_quote(operands, keyword_start)?,
                    b"TJ" => self.show_array(operands, keyword_start)?,
                    _ => self.show_one(operands, keyword, keyword_start)?,
                }
            }
            b"w" | b"J" | b"j" | b"M" => {
                if let Some(value) = plain_numbers(operands).first() {
                    self.graphics.set_line_parameter(keyword, *value);
                }
            }
            b"d" => self.graphics.dash_operator(operands),
            b"m" => self.begin_subpath(operands),
            b"l" => self.extend_subpath(operands),
            b"c" | b"v" | b"y" => self.curve_subpath(keyword, operands),
            b"re" => self.add_rectangle(operands),
            b"h" => self.close_subpath(),
            b"W" | b"W*" => {
                if let Some(path) = self.path.as_mut() {
                    path.clips = Some(if keyword == b"W" { "W" } else { "W*" });
                }
            }
            b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*" => {
                self.paint_path(keyword, keyword_start)?;
            }
            b"n" => self.end_path(keyword_start.saturating_add(keyword.len())),
            b"Do" => self.do_xobject(operands, keyword_start)?,
            b"gs" => self.ext_gstate(operands, keyword_start)?,
            _ => {}
        }
        Ok(())
    }
}

/// What one reading of `content` costs of [`MAX_WALKED`].
fn entry_work(content: &[u8]) -> u64 {
    u64::try_from(content.len())
        .unwrap_or(u64::MAX)
        .saturating_add(ENTRY_CHARGE)
}

/// How many tests of a sample against a region [`cleared_cells`] makes: each region's own block of
/// samples, so that the work grows with what is marked and not with how far apart the marks lie.
fn clearing_work(layout: ImageLayout, (ctm, regions): (Transform, &[[f32; 4]])) -> u64 {
    let inverse = ctm.invert();
    let extent = |(from, to): (usize, usize)| to.saturating_sub(from);
    regions.iter().fold(0u64, |tests, region| {
        let (columns, rows) = candidate_block(inverse, layout, *region);
        let block = extent(columns).saturating_mul(extent(rows));
        // A region clear of the picture is looked at once all the same.
        tests.saturating_add(u64::try_from(block).unwrap_or(u64::MAX).max(1))
    })
}

/// The operands an operator is given: the last of those before it, as many as Annex A gives it.
///
/// §7.8.2 has an operator's operands "immediately precede that operator", so of more than it takes
/// the first are left over and are none of its own, which is how the interpreter reads them. An
/// operator this walk reads whole, whatever stands before it, is answered with every operand.
fn own_operands<'o>(keyword: &[u8], operands: &'o [(Operand, usize)]) -> &'o [(Operand, usize)] {
    let takes = match keyword {
        b"cm" | b"Tm" | b"c" => 6,
        b"re" | b"v" | b"y" => 4,
        b"\"" => 3,
        b"m" | b"l" | b"Tf" | b"BDC" => 2,
        b"w" | b"J" | b"j" | b"M" | b"Tc" | b"Tw" | b"Tz" | b"Tr" | b"Tj" | b"'" | b"Do"
        | b"gs" | b"sh" | b"BMC" => 1,
        _ => return operands,
    };
    operands
        .get(operands.len().saturating_sub(takes)..)
        .unwrap_or(operands)
}

/// The page's resources and whose they are: its own where its dictionary states them, an
/// ancestor's where it does not (§7.7.3.4), a reference to an object the file does not hold being
/// no statement (§7.3.10).
fn page_resources(document: &Document, page: &Page, counts: &HashMap<u32, usize>) -> InForce {
    let private =
        stated_resources(document, &page.dict, counts).is_some_and(|own| own.held.private);
    InForce {
        names: (*page.resources).clone(),
        held: Held {
            of_page: true,
            private,
        },
    }
}

/// The `/Resources` a page's or a form's dictionary states itself, or `None` where it states none.
fn stated_resources(
    document: &Document,
    dict: &Dictionary,
    counts: &HashMap<u32, usize>,
) -> Option<InForce> {
    let entry = dict.get("Resources")?;
    let names = document.resolve(entry).as_dict()?.clone();
    Some(InForce {
        names,
        held: Held {
            of_page: false,
            private: held_once(entry, counts),
        },
    })
}

/// Whether a dictionary's entry is held by that dictionary alone: written directly in it, or an
/// object the whole document refers to once.
fn held_once(entry: &Object, counts: &HashMap<u32, usize>) -> bool {
    entry
        .as_reference()
        .is_none_or(|id| counts.get(&id.number) == Some(&1))
}

/// The plain numeric operands, in order (the geometry operators take only numbers).
fn plain_numbers(operands: &[(Operand, usize)]) -> Vec<f64> {
    operands
        .iter()
        .filter_map(|(operand, _)| match operand {
            Operand::Number(value) => Some(*value),
            _ => None,
        })
        .collect()
}

/// The first number, or zero.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a text-state scalar is far inside f32"
)]
fn first(numbers: &[f64]) -> f32 {
    numbers.first().copied().unwrap_or(0.0) as f32
}

/// A dictionary's `/Matrix` (Table 93's, a pattern's, Table 78's), or the identity it defaults to.
fn stated_matrix(document: &Document, dict: &Dictionary) -> Transform {
    numbers(document, dict, "Matrix")
        .and_then(|values| {
            matrix(
                &values
                    .iter()
                    .map(|value| f64::from(*value))
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap_or(Transform::IDENTITY)
}

/// A six-number matrix operand as a transform.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a content-stream matrix component is far inside f32"
)]
fn matrix(numbers: &[f64]) -> Option<Transform> {
    if let [a, b, c, d, e, f] = numbers {
        Some(Transform::new(
            *a as f32, *b as f32, *c as f32, *d as f32, *e as f32, *f as f32,
        ))
    } else {
        None
    }
}

/// The pattern name a `scn` or `SCN` operator's operands end with, if they name one (§8.6.8).
fn pattern_name(operands: &[(Operand, usize)]) -> Option<Vec<u8>> {
    operands
        .iter()
        .rev()
        .find_map(|(operand, _)| match operand {
            Operand::Name(bytes) => Some(bytes.clone()),
            _ => None,
        })
}

/// The linear part of a transform (its translation dropped).
fn linear(transform: Transform) -> Transform {
    Transform::new(transform.a, transform.b, transform.c, transform.d, 0.0, 0.0)
}

/// One string's byte offsets and lengths per code.
///
/// A simple font's code is one byte (§9.6). A composite font's is what §9.7.6.2's matching
/// against the codespace ranges extracts, taken by [`pdf_font::cmap::CMap::next_code`] — the
/// function the reader decodes with, including §9.7.6.3's rule for how many bytes a code outside
/// every range consumes — so a removed code takes exactly its own bytes and no neighbour's.
fn split_codes(bytes: &[u8], codes: &Codes) -> Vec<(usize, usize)> {
    let Codes::Composite(composite) = codes else {
        return (0..bytes.len()).map(|start| (start, 1)).collect();
    };
    let cmap = &composite.cmap;
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(rest) = bytes.get(start..).filter(|rest| !rest.is_empty()) {
        let length = usize::from(cmap.next_code(rest).length()).max(1);
        out.push((start, length.min(rest.len())));
        start = start.saturating_add(length);
    }
    out
}

/// Reads a `[ … ]` array's elements from the lexer, noting where one is neither a string nor a
/// number and dropping what a nested array holds.
fn collect_array(lexer: &mut Lexer<'_>) -> Vec<ArrayElement> {
    let mut elements = Vec::new();
    let mut depth = 0usize;
    while let Some(token) = lexer.next_token() {
        match token {
            Token::ArrayClose if depth == 0 => break,
            Token::ArrayClose => {
                depth = depth.saturating_sub(1);
                elements.push(ArrayElement::Null);
            }
            Token::ArrayOpen => {
                depth = depth.saturating_add(1);
                elements.push(ArrayElement::Null);
            }
            Token::DictOpen => {
                skip_dictionary(lexer);
                elements.push(ArrayElement::Other);
            }
            Token::Keyword(keyword) if keyword == b"null" => elements.push(ArrayElement::Null),
            Token::Integer(value) if depth == 0 => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a TJ adjustment is far inside f64"
                )]
                elements.push(ArrayElement::Number(value as f64));
            }
            Token::Real(value) if depth == 0 => elements.push(ArrayElement::Number(value)),
            Token::String(bytes) if depth == 0 => elements.push(ArrayElement::Str(bytes)),
            _ => elements.push(ArrayElement::Other),
        }
    }
    elements
}

/// Consumes a `<< … >>` dictionary, having read its opening, so its bytes never reach the walk.
fn skip_dictionary(lexer: &mut Lexer<'_>) {
    let mut depth = 1usize;
    while depth > 0 {
        match lexer.next_token() {
            Some(Token::DictOpen) => depth = depth.saturating_add(1),
            Some(Token::DictClose) => depth = depth.saturating_sub(1),
            Some(_) => {}
            None => break,
        }
    }
}

/// Applies the byte-range edits to the content, leaving every other byte exactly as it was.
fn apply_edits(content: &[u8], mut edits: Vec<(usize, usize, Vec<u8>)>) -> Vec<u8> {
    edits.sort_by_key(|(start, _, _)| *start);
    let mut out = Vec::with_capacity(content.len());
    let mut cursor = 0usize;
    for (start, end, replacement) in edits {
        if start < cursor || end > content.len() || start > end {
            // Overlapping or out-of-range edits are not produced by the walk; skipping one
            // rather than corrupting the stream keeps a defect visible as a code-count mismatch.
            continue;
        }
        out.extend_from_slice(&content[cursor..start]);
        out.extend_from_slice(&replacement);
        cursor = end;
    }
    out.extend_from_slice(&content[cursor..]);
    out
}

/// A positive integer dimension entry (`/Width`, `/Height`), or a refusal naming it.
fn positive_dim(
    document: &Document,
    dict: &Dictionary,
    key: &str,
    shown: &str,
) -> Result<usize, String> {
    match document.integer_key(dict, key) {
        Some(value) if value > 0 => usize::try_from(value)
            .map_err(|_| format!("the image /{shown}'s /{key} overflows; the page is refused")),
        _ => Err(format!(
            "the image /{shown} has no positive /{key}; the page is refused"
        )),
    }
}

/// The packed length of one image row in bytes: §8.9.5.2's samples run left to right within a
/// row, each row filled to a byte boundary. `None` where the grid overflows `usize`.
fn row_stride(layout: ImageLayout) -> Option<usize> {
    let bits = layout
        .width
        .checked_mul(layout.components)?
        .checked_mul(layout.bits)?;
    Some(bits.div_ceil(8))
}

/// `/Decode` pairs read at `precision` restated for samples written at `bits` with the same
/// integers, flattened as §8.9.5.2's array takes them.
///
/// §8.9.5.2 maps a sample `x` to `D min + x × (D max − D min) ÷ (2^n − 1)`, so an integer read
/// at `n = precision` and written at `n = bits` keeps its value when the pair's far end becomes
/// `D min + (D max − D min) × (2^bits − 1) ÷ (2^precision − 1)` — which is the pair itself where
/// the two depths agree.
#[must_use]
pub fn widened_decode(pairs: &[(f32, f32)], precision: u8, bits: usize) -> Vec<f32> {
    let highest = |depth: u32| f64::from(1u32.checked_shl(depth).unwrap_or(0).saturating_sub(1));
    let from = highest(u32::from(precision)).max(1.0);
    let to = highest(u32::try_from(bits).unwrap_or(8));
    pairs
        .iter()
        .flat_map(|(low, high)| {
            let (low, high) = (f64::from(*low), f64::from(*high));
            [narrow(low), narrow((high - low).mul_add(to / from, low))]
        })
        .collect()
}

/// The `/Decode` pair a reader maps each component of a packed image through: the dictionary's
/// where it states one, Table 88's default for the space otherwise (§8.9.5.2).
fn decode_pairs(
    document: &Document,
    dict: &Dictionary,
    space: &ColourSpace,
    bits: usize,
) -> Vec<(f32, f32)> {
    let stated: Vec<f32> = stated::leading(document, dict, "Decode")
        .into_iter()
        .map(narrow)
        .collect();
    let bits = u32::try_from(bits).unwrap_or(8);
    (0..space.components())
        .map(|component| {
            let at = component.saturating_mul(2);
            match (stated.get(at), stated.get(at.saturating_add(1))) {
                (Some(low), Some(high)) => (*low, *high),
                _ => space.default_decode(component, bits),
            }
        })
        .collect()
}

/// §11.6.5.2's matte colour as the samples §8.9.5.2's map takes nearest to it, one per
/// component at that component's own depth — the map run backwards — or `None` where the matte
/// does not name one value for each pair.
fn matte_samples(matte: &[f32], pairs: &[(f32, f32)], depths: &[u8]) -> Option<Vec<u32>> {
    if matte.len() != pairs.len() || depths.len() != pairs.len() {
        return None;
    }
    Some(
        matte
            .iter()
            .zip(pairs)
            .zip(depths)
            .map(|((value, (low, high)), depth)| {
                let highest = 1u32
                    .checked_shl(u32::from(*depth))
                    .unwrap_or(0)
                    .saturating_sub(1);
                let span = f64::from(*high) - f64::from(*low);
                if span == 0.0 {
                    return 0;
                }
                let at = (f64::from(*value) - f64::from(*low)) / span * f64::from(highest);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped into 0..=highest, which a u32 holds, before the cast"
                )]
                let sample = at.round().clamp(0.0, f64::from(highest)) as u32;
                sample
            })
            .collect(),
    )
}

/// What [`cleared_image_samples`] produced for one image object.
struct ClearedSamples {
    /// The cleared samples, re-encoded `FlateDecode`.
    encoded: Vec<u8>,
    /// How the written dictionary describes them.
    written: Described,
    /// §7.4.9's opacity channel, cleared on the same grid and re-encoded, where one was carried.
    opacity: Option<Vec<u8>>,
    /// The grid they are on, where the source's samples were cut ([`split`]).
    grid: Option<ImageLayout>,
}

/// The image's samples with every region's samples zeroed, re-encoded with `FlateDecode`, and
/// how the written dictionary describes them.
///
/// §12.5.6.23: "that portion of the image data shall be destroyed". For a **codec-free** image the
/// samples come from [`Document::image_stream`], which runs every filter before the codec, so they
/// are the packed samples themselves; the codec-free precondition was proved at planning time
/// ([`Walk::plan_packed_clear`]) and is re-checked here rather than trusted across the two phases.
/// For a **codec** image ([`Walk::plan_codec_clear`]) the samples the filter delivered were taken
/// then and travel on the placement; the source stream's bytes are the codec's input, not samples,
/// so they are never read here. Either way every placement's region is cleared and the result
/// re-encoded `FlateDecode`. A §7.4.9 opacity channel is image data too, and it is cleared under
/// the same placements on the same grid, so the shape of what was removed does not survive in it.
fn cleared_image_samples(
    document: &Document,
    stream: &Stream,
    placements: &[ImageClear],
) -> Result<ClearedSamples, String> {
    let first = placements
        .first()
        .ok_or_else(|| "no placement to clear".to_owned())?;
    let Grid {
        mut samples,
        written,
        mut opacity,
        stride,
        layout,
    } = image_grid(document, stream, placements)?;
    let grid = (Split::of_all(placements) != Split::NONE).then_some(layout);
    clear_placements((&mut samples, stride, layout), opacity.as_mut(), placements)?;
    if let Source::Own(decoded) = &first.source
        && decoded.own.written_as_jpx()
    {
        // The opacity channel goes back inside the codestream it came out of, where Table 87's
        // `/SMaskInData` still says how to read it.
        let encoded = deep::encode(
            &samples,
            opacity.as_ref().map(|(channel, _)| channel.as_slice()),
            layout,
            &decoded.own,
        )?;
        return Ok(ClearedSamples {
            encoded,
            written,
            opacity: None,
            grid,
        });
    }
    let encoded = flate_encode(&samples, 6)
        .ok_or_else(|| "the cleared samples could not be re-encoded".to_owned())?;
    let opacity = opacity
        .map(|(channel, _)| {
            flate_encode(&channel, 6)
                .ok_or_else(|| "the cleared opacity channel could not be re-encoded".to_owned())
        })
        .transpose()?;
    Ok(ClearedSamples {
        encoded,
        written,
        opacity,
        grid,
    })
}

/// An image's samples on the grid its placements address, before any is cleared.
struct Grid {
    samples: Vec<u8>,
    written: Described,
    /// §7.4.9's opacity channel and its layout, where the codestream carried one.
    opacity: Option<(Vec<u8>, ImageLayout)>,
    stride: usize,
    /// The grid, whose samples are the source's or, where a placement asks for that, pieces of them
    /// ([`split`]).
    layout: ImageLayout,
}

/// The samples [`cleared_image_samples`] clears: the stream's own for a codec-free image, the
/// ones decoded at planning time for a codec image.
fn image_grid(
    document: &Document,
    stream: &Stream,
    placements: &[ImageClear],
) -> Result<Grid, String> {
    let first = placements
        .first()
        .ok_or_else(|| "no placement to clear".to_owned())?;
    let layout = first.layout;
    let split = Split::of_all(placements);
    let written_layout = split.of(layout);
    // All placements of one object read the same image, so any one's samples are the object's;
    // a codec-free image reads its packed samples from the stream instead. Either way the
    // placements' regions are unioned onto the samples below.
    let (mut samples, written) = match &first.source {
        Source::Packed => {
            let image = document
                .image_stream(stream)
                .ok_or_else(|| "the image no longer decodes to samples".to_owned())?;
            if image.codec.is_some() {
                return Err(
                    "the image is behind a codec whose samples this removal does not re-encode"
                        .to_owned(),
                );
            }
            (image.data.to_vec(), Described::Carried)
        }
        Source::Filtered(data) => (data.to_vec(), Described::Filtered { bits: layout.bits }),
        Source::Own(decoded) => (
            decoded.samples.to_vec(),
            Described::Own {
                layout: written_layout,
                own: Arc::clone(&decoded.own),
            },
        ),
    };
    let stride = row_stride(layout).ok_or_else(|| "the image grid overflows".to_owned())?;
    let expected = stride
        .checked_mul(layout.height)
        .ok_or_else(|| "the image grid overflows".to_owned())?;
    if samples.len() < expected {
        return Err("the image sample data is shorter than its declared grid".to_owned());
    }
    // Bytes past the samples the picture states are drawn by nothing, and may be rows cropped off it.
    samples.truncate(expected);
    // The opacity channel is one component on the picture's grid, at the picture's own written
    // depth.
    let opacity = match &first.source {
        Source::Own(decoded) => decoded.opacity.as_ref().map(|alpha| {
            (
                alpha.to_vec(),
                ImageLayout {
                    components: 1,
                    bits: decoded.own.bits,
                    ..layout
                },
            )
        }),
        Source::Packed | Source::Filtered(_) => None,
    };
    let overflows = || "the image grid overflows".to_owned();
    let (samples, opacity) = if split == Split::NONE {
        (samples, opacity)
    } else {
        let opacity = opacity.map(|(channel, layout)| {
            let channel = split.cut(&channel, layout).ok_or_else(overflows)?;
            Ok::<_, String>((channel, split.of(layout)))
        });
        (
            split.cut(&samples, layout).ok_or_else(overflows)?,
            opacity.transpose()?,
        )
    };
    Ok(Grid {
        samples,
        written,
        opacity,
        stride: row_stride(written_layout).ok_or_else(overflows)?,
        layout: written_layout,
    })
}

/// Clears every placement's region on the samples and on the opacity channel beside them.
fn clear_placements(
    (samples, stride, layout): (&mut [u8], usize, ImageLayout),
    mut opacity: Option<&mut (Vec<u8>, ImageLayout)>,
    placements: &[ImageClear],
) -> Result<(), String> {
    for clear in placements {
        let (floor, opacity_floor) = clear.source.cleared_floor();
        clear_region(
            samples,
            stride,
            layout,
            (clear.ctm, &clear.regions),
            raised(clear.fill.as_deref(), floor.as_deref()).as_deref(),
        );
        if let Some((channel, channel_layout)) = opacity.as_deref_mut() {
            let stride =
                row_stride(*channel_layout).ok_or_else(|| "the image grid overflows".to_owned())?;
            clear_region(
                channel,
                stride,
                *channel_layout,
                (clear.ctm, &clear.regions),
                opacity_floor.as_deref(),
            );
        }
    }
    Ok(())
}

/// What a cleared sample's components are set to: `fill`'s values, or the domain's zero, each held
/// at least to `floor`'s where a component's zero cannot be written back
/// ([`deep::cleared_floor`]).
fn raised(fill: Option<&[u32]>, floor: Option<&[u32]>) -> Option<Vec<u32>> {
    match (fill, floor) {
        (fill, None) => fill.map(<[u32]>::to_vec),
        (None, Some(floor)) => Some(floor.to_vec()),
        (Some(fill), Some(floor)) => Some(
            fill.iter()
                .zip(floor)
                .map(|(value, least)| (*value).max(*least))
                .collect(),
        ),
    }
}

/// The phrase the report gives each image whose 38-bit samples were cleared to 1 rather than the
/// domain's zero ([`deep::cleared_floor`]), one per image.
fn raised_images(images: &[ClearedImage]) -> Vec<String> {
    let mut ids: Vec<ObjectId> = images
        .iter()
        .filter(|image| image.raised)
        .map(|image| image.id)
        .collect();
    ids.sort_by_key(|id| id.number);
    ids.dedup();
    ids.into_iter()
        .map(|id| {
            format!(
                "§12.5.6.23 and ISO/IEC 15444-1 E-2: image XObject {}'s 38-bit samples under the \
                 region were cleared to 1 rather than 0, because a 38-bit JPEG 2000 codestream \
                 states no 0 (its coefficient -2^37 needs 38 magnitude bits, and E-2 gives at \
                 most 37); 1 is 2^-38 of the range from 0 and carries nothing of what was there",
                id.number
            )
        })
        .collect()
}

/// The phrase the report gives each image whose cleared samples went back as a raw codestream,
/// as the source's were ([`deep::Container::Codestream`], ADR 7053), one per image: the written
/// form departs from §7.4.9's full JPX structure exactly as the producer's did.
fn raw_codestream_images(images: &[ClearedImage]) -> Vec<String> {
    let mut written: Vec<(ObjectId, usize)> = images
        .iter()
        .filter_map(|image| match &image.written {
            Described::Own { layout, own }
                if own.written_as_jpx() && matches!(own.container, deep::Container::Codestream) =>
            {
                Some((image.id, layout.components))
            }
            _ => None,
        })
        .collect();
    written.sort_by_key(|(id, _)| id.number);
    written.dedup_by_key(|(id, _)| *id);
    written
        .into_iter()
        .map(|(id, components)| {
            format!(
                "§7.4.9: image XObject {}'s cleared samples were written back as a raw JPEG 2000 \
                 codestream, with no JP2 or JPX boxes, as the source's were: no colour \
                 specification §7.4.9 admits in a PDF's JPX data describes {components} colour \
                 components, so the output departs from the full JPX file structure as the \
                 producer's file did, and the dictionary's /ColorSpace governs \
                 (doc/questions/A2308)",
                id.number
            )
        })
        .collect()
}

/// Whether clearing the placements' regions would change a sample of the image as it stands:
/// the read-back of a written file (`verify`) asks it of every image the region meets, so a
/// sample that survived anywhere under the region is found, whatever value it was destroyed to.
fn region_still_held(
    document: &Document,
    stream: &Stream,
    placements: &[ImageClear],
) -> Result<bool, String> {
    let Grid {
        samples,
        mut opacity,
        stride,
        layout,
        ..
    } = image_grid(document, stream, placements)?;
    let before = (
        samples.clone(),
        opacity.as_ref().map(|(channel, _)| channel.clone()),
    );
    let mut samples = samples;
    clear_placements((&mut samples, stride, layout), opacity.as_mut(), placements)?;
    Ok(before.0 != samples || before.1 != opacity.map(|(channel, _)| channel))
}

/// Clears every sample a region covers any part of under one placement ([`cleared_cells`]): to the
/// domain's zero, or to `fill`'s integer per component where a matte decides the cleared value.
fn clear_region(
    samples: &mut [u8],
    stride: usize,
    layout: ImageLayout,
    (ctm, regions): (Transform, &[[f32; 4]]),
    fill: Option<&[u32]>,
) {
    cleared_cells(layout, (ctm, regions), |row, col| {
        zero_sample(samples, stride, layout, row, col);
        if let Some(fill) = fill {
            set_sample(samples, stride, layout, (row, col), fill);
        }
    });
}

/// How much of a sample a region may reach, in points, and not cover it, where it misses the sample's
/// middle: the rounding of a place on a page, a third of a micrometre.
///
/// A region drawn along the edge of a sample would otherwise take its neighbour as well. A page of
/// 14400 points a side (Annex C) has its places in steps of a thousandth of a point.
const SAMPLE_ROUNDING: f64 = 1.0 / 1024.0;

/// Whether a region covers any sample of the image under this placement.
fn takes_any(clear: &ImageClear) -> bool {
    let mut any = false;
    covered_cells(clear.written(), (clear.ctm, &clear.regions), |_, _| {
        any = true;
        false
    });
    any
}

/// Hands each sample a region covers any part of under one placement to `clear`, by its row and its
/// column: region by region, so that a sample two of them cover is handed over twice.
fn cleared_cells(
    layout: ImageLayout,
    place: (Transform, &[[f32; 4]]),
    mut clear: impl FnMut(usize, usize),
) {
    covered_cells(layout, place, |row, col| {
        clear(row, col);
        true
    });
}

/// [`cleared_cells`], until `goes_on` answers that it has seen enough.
///
/// A sample is one value for the whole of its area, so what a region covers of that area is said by
/// all of it, wherever the sample's middle lies (ADR 10634). A sample that reaches far past the region
/// is cut before it is asked about ([`split`]).
fn covered_cells(
    layout: ImageLayout,
    (ctm, regions): (Transform, &[[f32; 4]]),
    mut goes_on: impl FnMut(usize, usize) -> bool,
) {
    let axes = SampleAxes::new(layout, ctm);
    for region in regions {
        let spans = axes.under(*region);
        let (cols, rows) = candidate_block(ctm.invert(), layout, *region);
        for row in rows.0..rows.1 {
            for col in cols.0..cols.1 {
                if axes.is_covered(&spans, (row, col)) && !goes_on(row, col) {
                    return;
                }
            }
        }
    }
}

/// The directions in which a sample and a region may lie clear of each other: two convex shapes do
/// where they are apart along one of the normals of their sides.
struct SampleAxes(Vec<Axis>);

/// One direction, with where the samples of a grid lie along it.
struct Axis {
    /// The direction in the display list's space, of length one.
    normal: [f64; 2],
    /// Where the middle of the first sample of the first row lies.
    first: f64,
    /// How much further each column and each row lies.
    steps: [f64; 2],
    /// Half the length of every sample.
    reach: f64,
}

impl SampleAxes {
    fn new(layout: ImageLayout, ctm: Transform) -> Self {
        let count = |samples: usize| f64::from(u32::try_from(samples).unwrap_or(u32::MAX)).max(1.0);
        // §8.9.4: the image is a unit square with the first sample at the upper left, so a row
        // further on lies further down it.
        let across = [ctm.a, ctm.b].map(|side| f64::from(side) / count(layout.width));
        let down = [ctm.c, ctm.d].map(|side| -f64::from(side) / count(layout.height));
        let corner = [(ctm.c, ctm.e), (ctm.d, ctm.f)]
            .map(|(side, origin)| f64::from(side) + f64::from(origin));
        let along =
            |normal: [f64; 2], side: [f64; 2]| normal[0].mul_add(side[0], normal[1] * side[1]);
        let axis = |normal: [f64; 2]| {
            let steps = [along(normal, across), along(normal, down)];
            Axis {
                normal,
                first: along(normal, corner) + f64::midpoint(steps[0], steps[1]),
                steps,
                reach: f64::midpoint(steps[0].abs(), steps[1].abs()),
            }
        };
        let mut directions = vec![axis([1.0, 0.0]), axis([0.0, 1.0])];
        // The sides of an upright sample have the region's own normals.
        let is_upright = (ctm.b == 0.0 && ctm.c == 0.0) || (ctm.a == 0.0 && ctm.d == 0.0);
        for side in [across, down].into_iter().filter(|_| !is_upright) {
            let length = side[0].hypot(side[1]);
            if length > 0.0 {
                directions.push(axis([-side[1] / length, side[0] / length]));
            }
        }
        Self(directions)
    }

    /// The part of each direction that `region` takes.
    fn under(&self, region: [f32; 4]) -> Vec<(f64, f64)> {
        let [x0, y0, x1, y1] = region.map(f64::from);
        self.0
            .iter()
            .map(|axis| {
                let ends = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                    .map(|(x, y)| axis.normal[0].mul_add(x, axis.normal[1] * y));
                ends.iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), end| {
                        (low.min(*end), high.max(*end))
                    })
            })
            .collect()
    }

    /// Whether the sample at `row` and `col` has some of its area under the region of `spans`: more
    /// than [`SAMPLE_ROUNDING`] along every direction, or its middle, which is all there is to ask of
    /// a sample smaller than that.
    fn is_covered(&self, spans: &[(f64, f64)], (row, col): (usize, usize)) -> bool {
        let at = |index: usize| f64::from(u32::try_from(index).unwrap_or(u32::MAX));
        self.0.iter().zip(spans).all(|(axis, (low, high))| {
            let middle = axis.steps[0].mul_add(at(col), axis.steps[1].mul_add(at(row), axis.first));
            let shared = (middle + axis.reach).min(*high) - (middle - axis.reach).max(*low);
            shared > SAMPLE_ROUNDING || (*low <= middle && middle <= *high)
        })
    }
}

/// The block of sample columns and rows a region can reach, over-approximated from its inverse-
/// mapped corners and padded by one sample; the exact per-sample test narrows it.
///
/// It is the whole grid where a picture is placed on a line or a point, whose transform has no
/// inverse.
fn candidate_block(
    inverse: Option<Transform>,
    layout: ImageLayout,
    region: [f32; 4],
) -> ((usize, usize), (usize, usize)) {
    let Some(inverse) = inverse else {
        return ((0, layout.width), (0, layout.height));
    };
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    let mut bottom = f32::INFINITY;
    let mut top = f32::NEG_INFINITY;
    for (x, y) in [
        (region[0], region[1]),
        (region[2], region[1]),
        (region[2], region[3]),
        (region[0], region[3]),
    ] {
        let point = inverse.apply(Point::new(x, y));
        left = left.min(point.x);
        right = right.max(point.x);
        bottom = bottom.min(point.y);
        top = top.max(point.y);
    }
    // v is measured up the unit square, `row` down from the top, so the smaller row bounds the
    // larger v.
    (
        span(left, right, layout.width),
        span(1.0 - top, 1.0 - bottom, layout.height),
    )
}

/// A padded, clamped `[start, end)` index range for a normalised span `lo..hi` over `n` samples.
fn span(lo: f32, hi: f32, n: usize) -> (usize, usize) {
    let scale = as_f32(n);
    let start = clamp_index((lo * scale).floor() - 1.0, n);
    let end = clamp_index((hi * scale).ceil() + 1.0, n);
    (start, end.max(start))
}

/// A finite scalar clamped into `[0, max]` and taken as an index; a non-finite one is `0`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped into [0, max] before the cast, so it is a valid usize index"
)]
fn clamp_index(value: f32, max: usize) -> usize {
    if !value.is_finite() {
        return 0;
    }
    value.clamp(0.0, as_f32(max)) as usize
}

/// A sample count as `f32` for the arithmetic of [`candidate_block`].
#[expect(
    clippy::cast_precision_loss,
    reason = "a MAX_SAMPLES-bounded count's imprecision only shifts the candidate block, which \
              the exact per-sample test then narrows; it never leaves a region sample uncleared"
)]
fn as_f32(value: usize) -> f32 {
    value as f32
}

/// Whether a point lies in an axis-aligned box, edges included (a sample centre on the boundary
/// is cleared — the safe direction).
fn contains(box_: [f32; 4], point: Point) -> bool {
    point.x >= box_[0] && point.x <= box_[2] && point.y >= box_[1] && point.y <= box_[3]
}

/// Zeroes the `components × bits` bits of one sample, MSB first within the row (§8.9.5.2). All
/// bit depths go through the same bit loop, so a 1-bit mask and a 16-bit colour need no special
/// case; the arithmetic cannot overflow because [`row_stride`] proved the grid fits `usize`.
fn zero_sample(samples: &mut [u8], stride: usize, layout: ImageLayout, row: usize, col: usize) {
    let per_sample = layout.components.saturating_mul(layout.bits);
    let bit_start = col.saturating_mul(per_sample);
    let row_base = row.saturating_mul(stride);
    for offset in 0..per_sample {
        let bit = bit_start.saturating_add(offset);
        let byte = row_base.saturating_add(bit / 8);
        if let Some(cell) = samples.get_mut(byte) {
            // `0x80 >> (bit % 8)` is the MSB-first mask for this bit within its byte, the same
            // packing `pdf_model::image` reads samples back with.
            *cell &= !(0x80u8 >> (bit % 8));
        } else {
            break;
        }
    }
}

/// Writes one sample's components as `values`, each `layout.bits` wide, MSB first within the row
/// (§8.9.5.2), over a sample [`zero_sample`] has already cleared — so only the one bits are set.
fn set_sample(
    samples: &mut [u8],
    stride: usize,
    layout: ImageLayout,
    (row, col): (usize, usize),
    values: &[u32],
) {
    let per_sample = layout.components.saturating_mul(layout.bits);
    let row_base = row.saturating_mul(stride);
    for (component, value) in values.iter().enumerate().take(layout.components) {
        let first = col
            .saturating_mul(per_sample)
            .saturating_add(component.saturating_mul(layout.bits));
        for offset in 0..layout.bits {
            let shift = layout.bits.saturating_sub(1).saturating_sub(offset);
            if value
                .checked_shr(u32::try_from(shift).unwrap_or(u32::MAX))
                .unwrap_or(0)
                & 1
                == 0
            {
                continue;
            }
            let bit = first.saturating_add(offset);
            if let Some(cell) = samples.get_mut(row_base.saturating_add(bit / 8)) {
                *cell |= 0x80u8 >> (bit % 8);
            }
        }
    }
}

/// The offset just past the `EI` that ends an inline image, given `resume` (past `EI` and its
/// delimiting white space) and the run's start.
///
/// [`pdf_model::inline_image::scan`] resumes past the white space §7.2.3 lets follow `EI`; the
/// splice ends at `EI` itself so that separator, part of the surrounding stream, is left exactly
/// as it was. Where the bytes before the trimmed point are not `EI` — a scan this walk did not
/// produce — the untrimmed `resume` is used, which never leaves the run half-spliced.
fn end_of_ei(content: &[u8], start: usize, resume: usize) -> usize {
    let mut end = resume.min(content.len());
    while end > start
        && content
            .get(end.saturating_sub(1))
            .is_some_and(u8::is_ascii_whitespace)
    {
        end = end.saturating_sub(1);
    }
    if end >= start.saturating_add(2) && content.get(end.saturating_sub(2)..end) == Some(&b"EI"[..])
    {
        end
    } else {
        resume
    }
}

/// The refusal of an inline image entry the writer cannot spell: a real §7.3.3 has no syntax for
/// (ADR 6925), refused by its key as an indirect value is.
fn inline_value_unwritten(key: &Name, refused: pdf_syntax::write::NonFinite) -> String {
    format!(
        "§8.9.7: an inline image meeting the region states /{}, a value no content stream can \
         carry ({refused}); the page is refused",
        String::from_utf8_lossy(key.as_bytes())
    )
}

/// Builds an inline image's `BI` … `ID` … `EI` run from a source dictionary and freshly encoded
/// data (§8.9.7), or refuses where a carried entry cannot be written inline.
///
/// The source dictionary is the one [`pdf_model::inline_image::scan`] expanded — Table 91's keys
/// in full and Table 92's colour-space and filter abbreviations resolved — so every entry is
/// written the long way, which §8.9.7 permits ("the abbreviations … may be used in place of the
/// full names"). The old encoding is dropped and this writer's own `/Filter /FlateDecode` and
/// exact `/Length` stated for the re-encoded bytes; every other entry — the grid, the colour
/// space, `/Decode`, `/ImageMask`, `/Interpolate`, `/Intent` — is carried unchanged, because the
/// cleared samples are still on the grid it describes.
///
/// A carried value must be one an inline image may hold: §8.9.7 makes the run part of a content
/// stream, where §7.3.8's indirect references cannot appear. A colour space the scan resolved
/// from a resource name (an `/ICCBased` space, a `/Separation` tint) is written as that name
/// again ([`colour_space_resource`]), which is how the producer stated it; a value that holds a
/// reference or a stream and that no resource name reaches is **refused by name** rather than
/// written with a reference no content stream can carry (principle 1).
fn build_inline_image(
    document: &Document,
    dict: &Dictionary,
    resources: &Dictionary,
    encoded: &[u8],
) -> Result<Vec<u8>, String> {
    let mut out = Vec::from(&b"BI"[..]);
    for (key, value) in dict.iter() {
        match key.as_bytes() {
            // Dropped: the old encoding is replaced below. §8.9.7's `/L` and `/Length` are one
            // key, and `/DP` is `/DecodeParms`; the scan has already expanded both.
            b"Filter" | b"DecodeParms" | b"DP" | b"Length" | b"L" => continue,
            _ => {}
        }
        if key.as_bytes() == b"ColorSpace"
            && !inline_safe(value)
            && let Some(named) = colour_space_resource(document, resources, value)
        {
            // The scan resolved a `/CS` name into the resource it names; the name is what an
            // inline image may carry, and the same resources are in force where it is written.
            out.extend_from_slice(b" /ColorSpace ");
            pdf_syntax::write::object(&Object::Name(named), &mut out)
                .map_err(|refused| inline_value_unwritten(key, refused))?;
            continue;
        }
        if !inline_safe(value) {
            return Err(format!(
                "§8.9.7: an inline image meeting the region states /{}, a value an inline image \
                 cannot carry (an indirect reference or stream lives in no content stream); the \
                 page is refused",
                String::from_utf8_lossy(key.as_bytes())
            ));
        }
        out.push(b' ');
        pdf_syntax::write::object(&Object::Name(key.clone()), &mut out)
            .map_err(|refused| inline_value_unwritten(key, refused))?;
        out.push(b' ');
        pdf_syntax::write::object(value, &mut out)
            .map_err(|refused| inline_value_unwritten(key, refused))?;
    }
    out.extend_from_slice(b" /Filter /FlateDecode /Length ");
    let mut length = String::new();
    let _ = write!(length, "{}", encoded.len());
    out.extend_from_slice(length.as_bytes());
    // §8.9.7: "the ID operator shall be followed by a single white-space character, and the next
    // character shall be interpreted as the first byte of image data" — one LINE FEED here — and
    // the /Length above "exclud[es] the white-space delimiting" the operators, so one LINE FEED
    // delimits the EI that follows the data.
    out.extend_from_slice(b" ID\n");
    out.extend_from_slice(encoded);
    out.extend_from_slice(b"\nEI");
    Ok(out)
}

/// The name under which the resources in force hold `value` as a colour space, if any.
///
/// §8.9.7 names two things an inline image's colour space may be — Table 92's device names, and
/// by a sentence of its own: "the value of the ColorSpace entry may also be the name of a colour
/// space in the ColorSpace subdictionary of the current resource dictionary".
/// [`pdf_model::inline_image::scan`] has resolved such a name into the resource's value so the
/// samples can be read, so writing the image back needs the name again: the key whose entry in
/// the current `/ColorSpace` subdictionary is that value.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.9.7 verbatim, and a quotation is not marked up"
)]
fn colour_space_resource(
    document: &Document,
    resources: &Dictionary,
    value: &Object,
) -> Option<Name> {
    let table = document.get_key(resources, "ColorSpace");
    table
        .as_dict()?
        .iter()
        .find(|(_name, entry)| *entry == value)
        .map(|(name, _entry)| name.clone())
}

/// Whether an object is one an inline image dictionary may carry (§8.9.7): a name, number,
/// boolean, string or an array of such. A dictionary, stream or indirect reference is not — a
/// content stream carries no §7.3.8 indirection — so a value holding one refuses the splice.
fn inline_safe(value: &Object) -> bool {
    match value {
        Object::Null
        | Object::Boolean(_)
        | Object::Integer(_)
        | Object::Real(_)
        | Object::String(_)
        | Object::Name(_) => true,
        Object::Array(items) => items.iter().all(inline_safe),
        Object::Dictionary(_) | Object::Stream(_) | Object::Reference(_) => false,
    }
}

/// Writes a number into a `TJ` array with a minimal, re-lexable representation.
fn write_number(out: &mut String, value: f64) {
    if !value.is_finite() {
        out.push_str(" 0");
        return;
    }
    if (value - value.round()).abs() < 1e-6 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a TJ adjustment rounded to an integer is far inside i64"
        )]
        let rounded = value.round() as i64;
        out.push(' ');
        let _ = write!(out, "{rounded}");
    } else {
        let text = format!(" {value:.3}");
        out.push_str(text.trim_end_matches('0').trim_end_matches('.'));
    }
}

/// Emits a byte string as a §7.3.4.2 literal string, escaping what a lexer would misread.
fn write_pdf_string(out: &mut String, bytes: &[u8]) {
    out.push('(');
    for &byte in bytes {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'(' => out.push_str("\\("),
            b')' => out.push_str("\\)"),
            0x20..=0x7e => out.push(byte as char),
            _ => {
                let _ = write!(out, "\\{byte:03o}");
            }
        }
    }
    out.push(')');
}

/// What [`write_document`] produced.
struct Written {
    name: String,
    bytes: u64,
    sanitised: bool,
    dangling: bool,
    /// Whether the catalog's `/PieceInfo` was dropped (§14.5, ADR 3717).
    catalog_pieces: bool,
    /// What each field and structure element written without its describing entries lost
    /// (`traces`, ADR 3725).
    restated: Vec<String>,
    /// The places outside the region that still hold words the removal took, some to a line (`traces`).
    survivors: Vec<String>,
    /// How many more there are ([`traces::named_places`]).
    unnamed: usize,
    /// What the search for that text could not read (`traces`).
    unsearched: Vec<String>,
    /// A sentence for each file beside this one that something marked stood in for ([`proxies`]).
    beside: Vec<String>,
    /// What of the marked content stays in the file in the producer's own objects ([`kept::said`]).
    stays: kept::Said,
    /// Each removed annotation's payload the output still carries (`traces::carried_payloads`),
    /// and the associated files of what the removal took (`traces::carried_files`).
    payloads: Vec<String>,
    /// What the removal reached in part that keeps its associated files: a structure element
    /// (§14.13.6), a document part and the document.
    associated: Vec<String>,
    /// What became of the document's PDF/UA claim.
    settlement: pdfua::Settlement,
}

/// An object the redacted page owns outright, whose replacement takes its slot in the output.
enum Owned<'a> {
    /// An image `XObject` whose samples the removal destroyed.
    Image(&'a ClearedImage),
    /// A form `XObject` whose own content the removal edited.
    Form(&'a FormEdit),
}

/// The redacted file's PDF/UA claim, settled: the slot the catalog's packet is written into where
/// the claim goes, with the packet without it, and what became of the claim.
///
/// A file keeps what it claimed where `unshown` is empty: no page was redacted, or the structure
/// tree was brought into line with every removal (`cut_traces`). The packet is a stream with no
/// reference in it, so it is placed as written rather than carried.
fn settle_claim(
    assembly: &mut Assembly<'_>,
    document: &Document,
    catalog: &Dictionary,
    unshown: &[pdfua::Unshown],
) -> Result<(Option<(ObjectId, Object)>, pdfua::Settlement), Refusal> {
    if unshown.is_empty() {
        return Ok((None, pdfua::carried(document)));
    }
    let Some(id) = catalog.get("Metadata").and_then(Object::as_reference) else {
        return Ok((None, pdfua::Settlement::Unclaimed));
    };
    let (id, held) = document.place_of(id);
    let Some(stream) = held.as_stream() else {
        return Ok((None, pdfua::Settlement::Unclaimed));
    };
    let Some(packet) = document.decoded_stream_data(stream) else {
        return Ok((None, pdfua::Settlement::Unclaimed));
    };
    let (bytes, settlement) = pdfua::settle_packet(&packet, unshown);
    if !matches!(settlement, pdfua::Settlement::Removed { .. }) {
        return Ok((None, settlement));
    }
    if assembly.copied(0, id).is_some() {
        return Err(Refusal::Assembly(format!(
            "the catalog's metadata stream, object {}, was already written, so its PDF/UA \
             identification could not be removed",
            id.number
        )));
    }
    let slot = assembly
        .replace(0, id)
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    Ok((
        Some((slot, pdfua::metadata_stream(&stream.dict, bytes))),
        settlement,
    ))
}

/// Assembles the redacted document and serialises it.
///
/// Every non-redacted page and its content stream crosses byte for byte (a copied slot); a
/// redacted page is *replaced* — its `/Contents` a new stream carrying the edited bytes, its
/// `/Redact` annotations removed (§12.5.6.23: "the redact annotations are removed"), and every
/// other entry carried into the output's numbering. The original content stream and the removed
/// annotations are then referenced by nothing and copied by nothing, which is what makes the
/// removal a removal rather than an orphan the file still holds.
#[expect(
    clippy::too_many_lines,
    reason = "one ordered assembly: replace, cut, copy the closure, place, look, serialise"
)]
fn write_document(
    (document, root): (&Document, ObjectId),
    applied: &mut [AppliedPage],
    (counts, uses): (&HashMap<u32, usize>, &HashMap<ObjectId, BTreeSet<usize>>),
    (plan, ceilings, checks, partial): (&RedactPlan, Ceilings, &[verify::Check], bool),
    (unsigning, account): (&Unsigning, &mut Option<Account>),
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
) -> Result<Written, Refusal> {
    let mut assembly = Assembly::new(vec![document]);
    // §14.4: the redacted file is the same document with content removed, so its permanent
    // identifier is the source's and only the changing one is new (ADR 3971, ADR 4036).
    assembly.set_permanent_identifier(pdf_syntax::serialize::permanent_identifier(document));
    // §12.8.1: a signature was computed over the source's bytes, which this file is not, so
    // every signed field crosses without its `/V` and the catalog without `/Perms` or `/DSS`, as
    // every other whole-file verb writes them (`signatures`, ADR 3969, ADR 4036, ADR 9319). An
    // edited catalog is replaced rather than copied, so neither is walked.
    let mut unsigned =
        unsigning.unsigned_objects(document, root, &pdf_syntax::serialize::Edits::new());
    crate::optimize::without_the_security_store(document, root, &mut unsigned);
    let unsigned_catalog = unsigned.remove(&root);
    let catalog = match &unsigned_catalog {
        Some(Object::Dictionary(edited)) => edited.clone(),
        _ => document.get(root).as_dict().cloned().unwrap_or_default(),
    };
    // §14.5: the document's content changed with any page's, so the catalog's private data is
    // dropped where a page was redacted (ADR 3717). The catalog is then replaced rather than
    // copied, so that its `/PieceInfo` is never walked and nothing only it reached is written.
    let catalog_pieces = !applied.is_empty() && catalog.get("PieceInfo").is_some();
    // §12.5.6.23 and §K.2: a removed widget's field value leaves the XFA packets too, or `/XFA`
    // goes whole (`xfa`, ADR 3789). Where it goes whole from an interactive form dictionary the
    // catalog states directly, or the catalog asks for pages generated from it, the catalog is
    // restated without them.
    // §12.5.6.23: a script that spells a removed field's value writes it back when a reader
    // runs it, so a redaction that would carry one is refused before anything is written
    // (`traces::restating_scripts`, 2324-D10).
    let gone = removed_annotations(applied);
    let taken = traces::Taken::of(document, applied);
    let values = traces::removed_values(document, &taken);
    let scripts = traces::restating_scripts(document, root, &gone, &values);
    if !scripts.is_empty() {
        return Err(Refusal::Assembly(format!(
            "§12.5.6.23: a script spells the value of a field whose widget the removal took, \
             and a reader that runs it would write the value back ({}); the redaction is \
             refused rather than carrying it",
            scripts.join(", ")
        )));
    }
    let xfa = xfa::reach(document, &gone);
    let needs_rendering = xfa.is_whole() && catalog.get("NeedsRendering").is_some();
    let direct_form =
        xfa.is_whole() && matches!(catalog.get("AcroForm"), Some(Object::Dictionary(_)));
    let replaced_root =
        (catalog_pieces || needs_rendering || direct_form || unsigned_catalog.is_some())
            .then(|| assembly.replace(0, root))
            .transpose()
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    for page in applied.iter_mut() {
        page.placed = assembly
            .replace(0, page.page_id)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }
    let (mut replaced, mut restated_slots, restated_tree, copy_keys, kept, unshown) =
        cut_traces(&mut assembly, document, (root, &catalog), (applied, counts))?;
    // A structure tree root the catalog states directly, restated, is written into the catalog,
    // which is then replaced rather than copied (ADR 3845).
    let replaced_root = match (replaced_root, &restated_tree) {
        (None, Some(_)) => Some(
            assembly
                .replace(0, root)
                .map_err(|error| Refusal::Assembly(error.to_string()))?,
        ),
        (placed, _) => placed,
    };
    replaced.extend(replaced_root.map(|_| root));
    let mut xfa_details = Vec::new();
    let mut packet_slots = Vec::new();
    match xfa {
        xfa::Reach::Untouched => {}
        xfa::Reach::Whole(reason) => {
            let detail = xfa::whole_detail(&reason, needs_rendering);
            match xfa::indirect_form(document, &catalog, detail.clone()) {
                Some(form) => {
                    if replaced.contains(&form.id) {
                        return Err(xfa::already_replaced(form.id));
                    }
                    let slot = assembly
                        .replace(0, form.id)
                        .map_err(|error| Refusal::Assembly(error.to_string()))?;
                    replaced.insert(form.id);
                    restated_slots.push((slot, form));
                }
                None => xfa_details.push(detail),
            }
        }
        xfa::Reach::Spliced(streams) => {
            for (stream, text, detail) in streams {
                if replaced.contains(&stream) {
                    return Err(xfa::already_replaced(stream));
                }
                let slot = assembly
                    .replace(0, stream)
                    .map_err(|error| Refusal::Assembly(error.to_string()))?;
                replaced.insert(stream);
                packet_slots.push((slot, stream, text));
                xfa_details.push(detail);
            }
        }
    }
    // A font only the region used takes its own slot, so every reference the closure copies
    // reaches the font written without its program (ADR 3962).
    let mut stripped_fonts: Vec<(ObjectId, ObjectId)> = Vec::new();
    for id in applied.iter().flat_map(|page| page.stripped_fonts.iter()) {
        if assembly.copied(0, *id).is_some() {
            continue;
        }
        let slot = assembly
            .replace(0, *id)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
        stripped_fonts.push((slot, *id));
    }
    // A signed field, and an indirect interactive form dictionary whose `/SigFlags` changes,
    // take their own slots, so every reference the closure copies reaches the edit. One another
    // removal already restated keeps that restatement.
    let mut unsigned_slots: Vec<(ObjectId, Object)> = Vec::new();
    for (id, edited) in unsigned {
        if assembly.copied(0, id).is_some() {
            continue;
        }
        let slot = assembly
            .replace(0, id)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
        unsigned_slots.push((slot, edited));
    }
    // ISO 14289's claim, asked once (ADR 4346): the structure tree was brought into line with
    // what the removal took, and the overlay drawn as an artifact (ADR 4429, ADR 4431), so the
    // claim goes only where the restated structure is not shown to keep the part, and then the
    // catalog's packet takes a slot of its own and crosses without the identification.
    let (metadata_slot, settlement) = settle_claim(&mut assembly, document, &catalog, &unshown)?;
    let Slots {
        replacements,
        private,
        forms: form_slots,
        images: image_slots,
        located: located_slots,
        holders,
    } = reserve_slots(&mut assembly, applied)?;
    // The reachable closure, pruned: a replaced page short-circuits the walk, so its old content
    // and its removed annotations are reached from nowhere else and never copied.
    let mapped_root = match replaced_root {
        Some(placed) => {
            let tree = restated_tree
                .as_ref()
                .map(|tree| restated_dict(&mut assembly, document, tree, (applied, &form_slots)))
                .transpose()?;
            place_catalog(
                &mut assembly,
                document,
                &catalog,
                (placed, tree),
                needs_rendering || direct_form,
            )?
        }
        None => copy_closure(&mut assembly, document, root, true)
            .map_err(|error| Refusal::Assembly(error.to_string()))?,
    };
    assembly.set_root(mapped_root);
    // §14.3.3's information dictionary, direct or indirect (`information`, ADR 3719). Its
    // `/ModDate` crosses as the source stated it: this verb has no clock to restate it with, and
    // with the catalog's private data gone nothing compares a data dictionary against it.
    let carried = crate::information::carry(document, |info| {
        copy_closure(&mut assembly, document, info, true).map(Some)
    })
    .and_then(|carried| carried.map(|info| info.place(&mut assembly)).transpose())
    .map_err(|error| Refusal::Assembly(error.to_string()))?;
    assembly.set_info(carried);

    place_restated(
        &mut assembly,
        document,
        &restated_slots,
        (applied, &form_slots),
    )?;
    xfa::place_packets(&mut assembly, document, &packet_slots)?;

    let placed_located =
        place_located(&mut assembly, document, applied, (&private, &located_slots))?;
    place_holders(&mut assembly, document, applied, &holders, &placed_located)?;
    for (index, page) in applied.iter().enumerate() {
        let copies = private.get(index).cloned().unwrap_or_default();
        let slots = form_slots.get(index);
        let carried = Carried {
            private: &copies,
            named: &slotted(
                (&page.names.forms, slots),
                (&page.names.images, page),
                &image_slots[index],
            ),
            overrides: &resolved(&page.names.overrides, placed_located.get(index)),
            masks: &slotted_masks(&page.names.masks, slots),
        };
        let object = build_page(&mut assembly, document, page, &carried)?;
        assembly
            .place(page.placed, object)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }

    // Each placement copy's own parent-tree key, by the slot the copy went into (ADR 3846).
    let copy_keys: HashMap<ObjectId, i64> = copy_keys
        .into_iter()
        .filter_map(|((page, edit), key)| {
            form_slots
                .get(page)
                .and_then(|slots| slots.get(edit))
                .map(|slot| (*slot, key))
        })
        .collect();
    for (placed, source, index) in replacements {
        let copies = private.get(index).cloned().unwrap_or_default();
        let (Some(page), Some(images)) = (applied.get(index), image_slots.get(index)) else {
            continue;
        };
        let object = match source {
            Owned::Image(image) => {
                let masks = masks_of(image, page, images);
                let copies = copies.into_iter().chain(masks).collect();
                build_cleared_image(&mut assembly, document, image, &copies)?
            }
            Owned::Form(form) => {
                let slots = form_slots.get(index);
                let carried = Carried {
                    private: &copies,
                    named: &slotted((&form.forms, slots), (&form.images, page), images),
                    overrides: &resolved(&form.overrides, placed_located.get(index)),
                    masks: &slotted_masks(&form.masks, slots),
                };
                let built = build_form(&mut assembly, document, form, &carried)?;
                match (built, copy_keys.get(&placed)) {
                    (Object::Stream(stream), Some(key)) => {
                        let mut stream = Stream::clone(&stream);
                        stream
                            .dict
                            .insert(Name::new(&b"StructParents"[..]), Object::Integer(*key));
                        Object::Stream(Arc::new(stream))
                    }
                    (built, _) => built,
                }
            }
        };
        assembly
            .place(placed, object)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }

    for (slot, id) in stripped_fonts {
        let object = font_without_program(&mut assembly, document, id)?;
        assembly
            .place(slot, object)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }
    for (slot, edited) in unsigned_slots {
        let object = carry(&mut assembly, document, &edited, 0)?;
        assembly
            .place(slot, object)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }
    if let Some((slot, packet)) = metadata_slot {
        assembly
            .place(slot, packet)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }

    let traces::Survivors { places, unsearched } =
        look_outside(&assembly, document, root, (applied, &values), &replaced);
    let (mut survivors, unnamed) = traces::named_places(places);
    survivors.extend(kept.descriptions);
    let still_written = |id: ObjectId| assembly.copied(0, id).is_some() && !replaced.contains(&id);
    // What the output carries of what a region cut is read from what was written (ADR 10538).
    let mut edited: HashSet<ObjectId> = kept::in_place(applied).collect();
    edited.extend(holders.keys());
    let is_carried = |id: ObjectId| still_written(id) && !edited.contains(&id);
    let stays = kept::said(document, applied, counts, (&is_carried, uses));
    let mut payloads = traces::carried_payloads(document, &taken, &still_written);
    payloads.extend(points_elsewhere(applied, &still_written));
    let origins = proxies::origins(document, applied, &still_written);
    payloads.extend(origins.still);
    let mut dropped: Vec<ObjectId> = applied
        .iter()
        .flat_map(|page| {
            let forms = page.forms.iter().map(|form| form.id);
            forms.chain(page.images.iter().map(|image| image.id))
        })
        .collect();
    dropped.sort_by_key(|id| (id.number, id.generation));
    dropped.dedup();
    let mut lost = traces::lost_files(document, &dropped, &taken);
    lost.extend(kept.lost);
    let (carried, went) = traces::carried_files(document, &lost, &still_written);
    payloads.extend(carried);

    let version = document
        .version()
        .unwrap_or(pdf_syntax::Version { major: 1, minor: 7 });
    let expanded = plan.names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: None,
    });
    let expanded = if partial {
        crate::pattern::Expanded {
            name: partially_redacted_name(&expanded.name),
            ..expanded
        }
    } else {
        expanded
    };
    // The file is written in memory first and read back (`verify`): what reaches the sink is a
    // file the removal's own walk found nothing left in, and a file it did find something in is
    // refused before a byte of it is written (ADR 3945).
    let mut bytes: Vec<u8> = Vec::new();
    let written = Protect::write(
        protect,
        &assembly,
        version,
        Options::new(Form::of(document)),
        &mut bytes,
    )
    .map_err(|error| Refusal::Assembly(format!("{}: {error}", expanded.name)))?;
    verify::written(&bytes, protect, checks, ceilings).map_err(|found| {
        Refusal::Assembly(format!(
            "§12.5.6.23: {}: the written file was read back and {found}; it is refused rather \
             than reported as a redaction",
            expanded.name
        ))
    })?;
    if let Some(account) = account {
        let stretches: Vec<&str> = went_in_words(applied, &values).collect();
        account::look(&bytes, protect, &stretches, account)
            .map_err(|found| Refusal::Assembly(format!("{}: {found}", expanded.name)))?;
    }
    let mut writer = sinks.open(&expanded.name).map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    writer.write_all(&bytes).map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    writer.flush().map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    drop(writer);
    Ok(Written {
        name: expanded.name,
        bytes: written.bytes,
        sanitised: expanded.sanitised,
        dangling: written.dangling > 0,
        catalog_pieces,
        settlement,
        restated: restated_slots
            .into_iter()
            .map(|(_, item)| item.detail)
            .chain(restated_tree.map(|tree| tree.detail))
            .filter(|detail| !detail.is_empty())
            .chain(xfa_details)
            .chain(went)
            .chain(origins.went)
            .collect(),
        survivors,
        unnamed,
        unsearched,
        beside: origins.beside,
        stays,
        payloads,
        associated: kept.files,
    })
}

/// What went, as words: each page's removed runs and the words of the annotations that went with them,
/// and `values`, those of the fields whose widgets did.
fn went_in_words<'a>(
    applied: &'a [AppliedPage],
    values: &'a [String],
) -> impl Iterator<Item = &'a str> {
    applied
        .iter()
        .flat_map(|page| page.runs.iter().chain(&page.removed.words))
        .chain(values)
        .map(String::as_str)
}

/// Diligence (§12.5.6.23) as the duty to look: every object the output carries, unchanged or
/// restated, is read for the text the removal took, and each place that holds it is answered
/// (`traces`).
///
/// The text is each page's removed runs, the words of the annotations the removal took and the
/// values of the fields whose widgets it took (2324-D10).
fn look_outside(
    assembly: &Assembly<'_>,
    document: &Document,
    root: ObjectId,
    (applied, values): (&[AppliedPage], &[String]),
    replaced: &HashSet<ObjectId>,
) -> traces::Survivors {
    let sought = words::Sought::of(went_in_words(applied, values));
    let crossed = |id: ObjectId| match assembly.copied(0, id) {
        None => traces::Crossed::Not,
        Some(slot) if replaced.contains(&id) => assembly
            .placed(slot)
            .cloned()
            .map_or(traces::Crossed::Not, traces::Crossed::Restated),
        Some(_) => traces::Crossed::Unchanged,
    };
    let mut found = traces::survivors(document, root, &crossed, &sought);
    // The streams the removal wrote, whose own words went with what it took ([`unread`]).
    for page in applied {
        let still_says =
            |stream: (&[u8], &Dictionary)| unread::still_says(document, stream, &sought);
        let held = still_says((&page.content, &page.resources));
        if !held.is_empty() {
            let named = format!(
                "what the content of page {} says of itself without showing it",
                page.number
            );
            found.places.push(traces::Survivor { named, held });
        }
        // The copies of one form are one place.
        let mut forms: BTreeMap<u32, words::Held> = BTreeMap::new();
        for form in &page.forms {
            let held = still_says((&form.content, &form.resources));
            if !held.is_empty() {
                forms.entry(form.id.number).or_default().extend(held);
            }
        }
        found.places.extend(forms.into_iter().map(|(number, held)| {
            let named = format!(
                "what the form of object {number}, cut on page {}, says of itself without showing it",
                page.number
            );
            traces::Survivor { named, held }
        }));
    }
    found
}

/// The point data of viewports the region met that the output still holds, because something else, most
/// often another page, names them ([`viewports`]).
fn points_elsewhere(applied: &[AppliedPage], written: &dyn Fn(ObjectId) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    for page in applied {
        let held = page.viewports.iter().flat_map(|restated| &restated.held);
        for id in held.filter(|id| written(**id)) {
            out.push(format!(
                "the /PtData of a viewport of page {}, which the removal took, is still written in {} \
                 {} R",
                page.number, id.number, id.generation
            ));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Writes each field and structure element [`cut_traces`] reserved a slot for, its remaining
/// entries carried into the output's numbering.
///
/// An element given a reference to a form's placement copy (ADR 3811) gains it here, where the
/// copy's slot is known: `form_slots` holds each page's, in the order of its form edits.
fn place_restated(
    assembly: &mut Assembly<'_>,
    document: &Document,
    slots: &[(ObjectId, traces::Restated)],
    placed: (&[AppliedPage], &[Vec<ObjectId>]),
) -> Result<(), Refusal> {
    for (slot, item) in slots {
        let dict = restated_dict(assembly, document, item, placed)?;
        assembly
            .place(*slot, Object::Dictionary(dict))
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }
    Ok(())
}

/// `item`'s dictionary with its entries carried into the output's numbering and each placement
/// copy it names added (ADR 3811).
fn restated_dict(
    assembly: &mut Assembly<'_>,
    document: &Document,
    item: &traces::Restated,
    (applied, form_slots): (&[AppliedPage], &[Vec<ObjectId>]),
) -> Result<Dictionary, Refusal> {
    let mut dict = Dictionary::new();
    for (key, value) in item.dict.iter() {
        dict.insert(key.clone(), carry(assembly, document, value, 0)?);
    }
    // Each copy named here was recorded by the walk of one of `applied`'s pages and given a slot
    // by `reserve_slots` from the same list, and that page's slot is taken before this runs, so
    // every lookup below answers; a miss would add no reference and leave the copy outside the
    // tree, which the element's report already counts as part of its content.
    let mut copy_of = |copied: &traces::Copied| -> Result<Option<_>, Refusal> {
        let Some(stream) = applied
            .iter()
            .position(|page| page.page_id == copied.page)
            .and_then(|at| form_slots.get(at))
            .and_then(|forms| forms.get(copied.copy))
        else {
            return Ok(None);
        };
        let Object::Reference(page) =
            carry(assembly, document, &Object::Reference(copied.page), 0)?
        else {
            return Ok(None);
        };
        Ok(Some((page, *stream, copied.mcid)))
    };
    for (path, copied) in &item.added {
        if let Some(reference) = copy_of(copied)? {
            traces::add_references(&mut dict, path, &[reference]);
        }
    }
    // A split's new element took `null` where each copy's sequence goes (ADR 3925).
    if !item.filled.is_empty()
        && let Some(Object::Array(list)) = dict.remove("K")
    {
        let mut list = list.to_vec();
        for (position, copied) in &item.filled {
            if let (Some(reference), Some(slot)) = (copy_of(copied)?, list.get_mut(*position)) {
                *slot = traces::marked_content_reference(reference);
            }
        }
        dict.insert(Name::new(&b"K"[..]), Object::Array(list.into()));
    }
    if !item.kids_added.is_empty() {
        let mut kids = match dict.remove("Kids") {
            Some(Object::Array(kids)) => kids.to_vec(),
            _ => Vec::new(),
        };
        kids.extend(item.kids_added.iter().copied().map(Object::Reference));
        dict.insert(Name::new(&b"Kids"[..]), Object::Array(kids.into()));
    }
    // `parent_tree::with_pairs` wrote a directly held tree's `/Kids` into it as an array, so
    // the leaf's reference is added to that array, after every producer kid (ADR 3850).
    if !item.parent_tree_kids.is_empty()
        && let Some(Object::Dictionary(mut tree)) = dict.remove("ParentTree")
    {
        let mut kids = match tree.remove("Kids") {
            Some(Object::Array(kids)) => kids.to_vec(),
            _ => Vec::new(),
        };
        kids.extend(item.parent_tree_kids.iter().copied().map(Object::Reference));
        tree.insert(Name::new(&b"Kids"[..]), Object::Array(kids.into()));
        dict.insert(Name::new(&b"ParentTree"[..]), Object::Dictionary(tree));
    }
    Ok(dict)
}

/// Every annotation the removal took, on any page.
fn removed_annotations(applied: &[AppliedPage]) -> HashSet<ObjectId> {
    applied
        .iter()
        .flat_map(|page| page.removed.annotations.iter().copied())
        .collect()
}

/// What [`cut_traces`] replaced, each slot it reserved with what goes into it, a structure tree
/// root the catalog states directly, restated, for the catalog to be written with, each
/// placement copy's own parent-tree key, by its page's index and the page's form edit, and each
/// widget outside the region whose appearance still draws a removed value (`traces`).
type Cut = (
    HashSet<ObjectId>,
    Vec<(ObjectId, traces::Restated)>,
    Option<traces::Restated>,
    Vec<((usize, usize), i64)>,
    traces::Kept,
    Vec<pdfua::Unshown>,
);

/// What [`key_placement_copies`] restates of the structure tree.
#[derive(Default)]
struct Keyed {
    /// Each placement copy's own key.
    keys: Vec<((usize, usize), i64)>,
    /// The parent tree's root, where it is an object of its own.
    node: Option<traces::Restated>,
    /// The new leaf a root with `/Kids` takes.
    leaf: Option<Dictionary>,
    /// The object holding the structure tree root, whose `/ParentTree` takes the leaf where the
    /// tree is written in it rather than as an object of its own (ADR 3850).
    holder: Option<ObjectId>,
}

/// The parent tree's extension [`key_placement_copies`] writes, with where the tree is.
struct Planned {
    extension: parent_tree::Extension,
    /// The object holding the structure tree root.
    holder: ObjectId,
    /// The structure tree root, as written.
    tree: Dictionary,
    /// The parent tree's root, and its object where it is one of its own.
    parents: (Dictionary, Option<ObjectId>),
}

impl Planned {
    /// Each copy given an entry of its own, as its page and the page's form edit.
    fn keyed(&self, applied: &[AppliedPage]) -> HashSet<(ObjectId, usize)> {
        self.extension
            .keys
            .iter()
            .filter_map(|((index, edit), _)| applied.get(*index).map(|page| (page.page_id, *edit)))
            .collect()
    }

    /// Writes into each copy's new entry the new element of a split under the sequence it names
    /// (`traces::Moved`): the entry is the form's array, and the new element replaces the
    /// producer's under that `/MCID` (ADR 3925).
    fn name_new_elements(&mut self, applied: &[AppliedPage], moved: &[traces::Moved]) {
        for item in moved {
            let Some(index) = applied.iter().position(|page| page.page_id == item.page) else {
                continue;
            };
            let Some(key) = self
                .extension
                .keys
                .iter()
                .find(|(at, _)| *at == (index, item.copy))
                .map(|(_, key)| *key)
            else {
                continue;
            };
            let Some((_, Object::Array(entry))) = self
                .extension
                .pairs
                .iter_mut()
                .find(|(pair_key, _)| *pair_key == key)
            else {
                continue;
            };
            let Ok(mcid) = usize::try_from(item.mcid) else {
                continue;
            };
            let mut slots = entry.to_vec();
            if slots.len() <= mcid {
                slots.resize(mcid.saturating_add(1), Object::Null);
            }
            if let Some(slot) = slots.get_mut(mcid) {
                *slot = Object::Reference(item.element);
            }
            *entry = slots.into();
        }
    }
}

/// Each copy of a form that states `/StructParents` given a key and an entry of its own in the
/// structural parent tree (`parent_tree`): a placement's copy (ADR 1363, ADR 3846) and a page's
/// copy of a form it does not own (ADR 1196, ADR 3849). `None` where the tree cannot be read or
/// extended: nothing is keyed, and the copies keep the form's.
fn plan_placement_keys(
    document: &Document,
    (root, catalog): (ObjectId, &Dictionary),
    applied: &[AppliedPage],
) -> Option<Planned> {
    let mut copies = Vec::new();
    for (index, page) in applied.iter().enumerate() {
        for (edit, form) in page.forms.iter().enumerate() {
            let key = document
                .get(form.id)
                .as_stream()
                .and_then(|stream| document.integer_key(&stream.dict, "StructParents"));
            // Every copy, whether of one placement or of the whole form for this page: the
            // producer's form stays in the output for whatever else draws it, with its own key.
            let Some(key) = key.filter(|_| form.private) else {
                continue;
            };
            let taken = page
                .reached
                .iter()
                .filter(|reached| {
                    reached.copy == Some(edit) && reached.stream == Some(form.id) && reached.whole
                })
                .map(|reached| reached.mcid)
                .collect();
            copies.push(parent_tree::Copy {
                at: (index, edit),
                key,
                taken,
            });
        }
    }
    let stated = catalog
        .get("StructTreeRoot")
        .filter(|_| !copies.is_empty())?;
    let holder = stated.as_reference().unwrap_or(root);
    let tree = document.resolve(stated);
    let tree = tree.as_dict()?;
    let stated_parents = tree.get("ParentTree")?;
    let at = stated_parents.as_reference();
    let parents = document.resolve(stated_parents);
    let parents = parents.as_dict()?;
    let stated_next = document.integer_key(tree, "ParentTreeNextKey");
    let extension = parent_tree::extend(document, (parents, at), stated_next, &copies)?;
    Some(Planned {
        extension,
        holder,
        tree: tree.clone(),
        parents: (parents.clone(), at),
    })
}

/// Writes [`plan_placement_keys`]' extension: the structure tree root in `restated` is restated,
/// or added, with the new `/ParentTreeNextKey` and, where it holds the parent tree directly, the
/// tree (with its new leaf, where it has `/Kids`, added once numbered: ADR 3850); a parent tree
/// that is an object is answered to be restated.
fn key_placement_copies(
    document: &Document,
    planned: Option<Planned>,
    restated: &mut Vec<traces::Restated>,
) -> Keyed {
    let Some(Planned {
        extension,
        holder,
        tree,
        parents: (parents, at),
    }) = planned
    else {
        return Keyed::default();
    };
    let (node, leaf) = parent_tree::with_pairs(document, &parents, &extension.pairs);
    let detail = format!(
        "the structural parent tree given an entry of its own for each of {} copies of a \
         form, the copy's /StructParents its key",
        extension.keys.len()
    );
    let position = restated.iter().position(|item| item.id == holder);
    let item = if let Some(position) = position
        && let Some(item) = restated.get_mut(position)
    {
        item.detail = format!("{}; {detail}", item.detail);
        item
    } else {
        restated.push(traces::Restated {
            id: holder,
            dict: tree,
            detail,
            added: Vec::new(),
            kids_added: Vec::new(),
            parent_tree_kids: Vec::new(),
            filled: Vec::new(),
        });
        let Some(item) = restated.last_mut() else {
            return Keyed::default();
        };
        item
    };
    item.dict.insert(
        Name::new(&b"ParentTreeNextKey"[..]),
        Object::Integer(extension.next),
    );
    let node = if let Some(id) = at {
        Some(traces::Restated {
            id,
            dict: node,
            detail: String::new(),
            added: Vec::new(),
            kids_added: Vec::new(),
            parent_tree_kids: Vec::new(),
            filled: Vec::new(),
        })
    } else {
        item.dict
            .insert(Name::new(&b"ParentTree"[..]), Object::Dictionary(node));
        None
    };
    Keyed {
        keys: extension.keys,
        node,
        leaf,
        holder: Some(holder),
    }
}

/// Writes §12.5.6.23's removed annotations as the null object, so that no reference to one — a
/// popup's `/Parent`, a reply's `/IRT`, a field's `/Kids`, an `OBJR` — copies it back, and
/// reserves a slot for each field and structure element that described what was removed, to be
/// restated without it (`traces`, ADR 3725). Taken before the closure walk, which both cut.
///
/// A stream that only the structure tree would still reach is written as the null object
/// ([`named::gone`]). An element the removal emptied is written as the null object too, so that the parent tree's
/// entries naming it name nothing (`traces::emptied`, ADR 4429).
///
/// Answers every source object this replaced, the redacted pages' included, each slot with what
/// goes into it, and what of ISO 14289 the restated structure cannot be shown to keep.
fn cut_traces(
    assembly: &mut Assembly<'_>,
    document: &Document,
    (root, catalog): (ObjectId, &Dictionary),
    (applied, counts): (&[AppliedPage], &HashMap<u32, usize>),
) -> Result<Cut, Refusal> {
    let assembly_error =
        |error: pdf_syntax::serialize::AssemblyError| Refusal::Assembly(error.to_string());
    let mut gone: Vec<ObjectId> = applied
        .iter()
        .flat_map(|page| page.removed.annotations.iter().copied())
        .collect();
    gone.sort_by_key(|id| (id.number, id.generation));
    gone.dedup();
    let (gone_from_file, unwritten) = named::gone(document, applied, counts);
    let mut replaced: HashSet<ObjectId> = applied.iter().map(|page| page.page_id).collect();
    written_null(assembly, &gone, &mut replaced)?;
    written_null(assembly, &unwritten, &mut replaced)?;
    let items: Vec<traces::Item> = applied
        .iter()
        .flat_map(|page| {
            page.reached.iter().map(|reached| traces::Item {
                page: page.page_id,
                reached: *reached,
            })
        })
        .collect();
    let (mut restated, descriptions) = traces::field_values(
        document,
        &gone_from_file.annotations,
        &traces::Taken::of(document, applied),
    );
    let mut kept = traces::Kept {
        descriptions,
        files: traces::files_of_the_whole(
            document,
            catalog,
            &applied.iter().map(|page| page.page_id).collect::<Vec<_>>(),
        ),
        lost: Vec::new(),
    };
    let placements: Vec<(ObjectId, usize, ObjectId)> = applied
        .iter()
        .flat_map(|page| {
            page.forms
                .iter()
                .enumerate()
                .filter(|(_, form)| form.private)
                .map(|(edit, form)| (page.page_id, edit, form.id))
        })
        .collect();
    // The copies' parent-tree keys come first, since an element is split only for copies that
    // have an entry of their own to name the new element (ADR 3925); the new elements take
    // numbers the source does not use, which `assembly.replace` below maps into the output.
    let mut planned = plan_placement_keys(document, (root, catalog), applied);
    let keyed_copies = planned
        .as_ref()
        .map_or_default(|planned| planned.keyed(applied));
    let elements = traces::elements(
        document,
        (root, catalog),
        (&items, &placements),
        &gone_from_file,
        (&keyed_copies, document.next_object_number_searched()),
    )?;
    kept.descriptions.extend(elements.kept.descriptions);
    kept.files.extend(elements.kept.files);
    kept.lost = elements.kept.lost;
    restated.extend(elements.restated);
    written_null(assembly, &elements.pruned, &mut replaced)?;
    // A described element kept without its description, and an element split for a form's
    // copies, whose new elements this verb does not show meet the part (A1767, ADR 4430).
    let unshown: Vec<pdfua::Unshown> = [
        (!elements.undescribed.is_empty()).then_some(pdfua::Unshown::FigureUndescribed),
        (!elements.moved.is_empty()).then_some(pdfua::Unshown::RedactedContentUnreconciled),
    ]
    .into_iter()
    .flatten()
    .collect();
    if let Some(planned) = planned.as_mut() {
        planned.name_new_elements(applied, &elements.moved);
    }
    let mut keyed = key_placement_copies(document, planned, &mut restated);
    let node = keyed.node.as_ref().map(|node| node.id);
    restated.extend(keyed.node.take());
    let mut restated_slots = Vec::new();
    let mut tree = None;
    for item in restated {
        if item.id == root {
            tree = Some(item);
            continue;
        }
        if replaced.contains(&item.id) || assembly.copied(0, item.id).is_some() {
            continue;
        }
        let slot = assembly.replace(0, item.id).map_err(assembly_error)?;
        replaced.insert(item.id);
        restated_slots.push((slot, item));
    }
    if !place_leaf(assembly, &mut keyed, node, (&mut restated_slots, &mut tree))? {
        return Ok((replaced, restated_slots, tree, Vec::new(), kept, unshown));
    }
    Ok((replaced, restated_slots, tree, keyed.keys, kept, unshown))
}

/// Writes each of `ids` as the null object, where no other replacement or copy took it first.
fn written_null(
    assembly: &mut Assembly<'_>,
    ids: &[ObjectId],
    replaced: &mut HashSet<ObjectId>,
) -> Result<(), Refusal> {
    let assembly_error =
        |error: pdf_syntax::serialize::AssemblyError| Refusal::Assembly(error.to_string());
    for id in ids {
        if replaced.contains(id) || assembly.copied(0, *id).is_some() {
            continue;
        }
        let slot = assembly.replace(0, *id).map_err(assembly_error)?;
        assembly.place(slot, Object::Null).map_err(assembly_error)?;
        replaced.insert(*id);
    }
    Ok(())
}

/// Gives the parent tree's new leaf a slot and its reference a place after every producer kid:
/// the `/Kids` of the tree's root where that is an object of its own (`node`), or of the tree the
/// structure tree root holds directly (ADR 3850). Answers `false` where the object that takes the
/// new pairs was not restated, so that no copy is keyed into a tree that lacks its entry.
fn place_leaf(
    assembly: &mut Assembly<'_>,
    keyed: &mut Keyed,
    node: Option<ObjectId>,
    (restated_slots, tree): (
        &mut Vec<(ObjectId, traces::Restated)>,
        &mut Option<traces::Restated>,
    ),
) -> Result<bool, Refusal> {
    // A tree held directly with `/Nums` took its pairs in the root, which is restated already.
    if node.is_none() && keyed.leaf.is_none() {
        return Ok(true);
    }
    let item = match node.or(keyed.holder) {
        Some(id) if node.is_none() && tree.as_ref().is_some_and(|tree| tree.id == id) => {
            tree.as_mut()
        }
        Some(id) => restated_slots
            .iter_mut()
            .find(|(_, item)| item.id == id)
            .map(|(_, item)| item),
        None => None,
    };
    let Some(item) = item else {
        return Ok(false);
    };
    let Some(leaf) = keyed.leaf.take() else {
        return Ok(true);
    };
    let slot = assembly
        .reserve()
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    if node.is_some() {
        item.kids_added.push(slot);
    } else {
        item.parent_tree_kids.push(slot);
    }
    let id = item.id;
    restated_slots.push((
        slot,
        traces::Restated {
            id,
            dict: leaf,
            detail: String::new(),
            added: Vec::new(),
            kids_added: Vec::new(),
            parent_tree_kids: Vec::new(),
            filled: Vec::new(),
        },
    ));
    Ok(true)
}

/// Writes the catalog into the slot `placed` with every entry but `/PieceInfo` carried (§14.5,
/// ADR 3717), and answers the slot. Where `without_xfa`, Table 29's `/NeedsRendering` is left out
/// and a directly stated interactive form dictionary is written without its `/XFA` (`xfa`, ADR
/// 3789). A structure tree root the catalog states directly is written as `tree` where the
/// removal restated it (ADR 3845), already in the output's numbering.
fn place_catalog(
    assembly: &mut Assembly<'_>,
    document: &Document,
    catalog: &Dictionary,
    (placed, tree): (ObjectId, Option<Dictionary>),
    without_xfa: bool,
) -> Result<ObjectId, Refusal> {
    let mut written = Dictionary::new();
    let mut tree = tree;
    for (key, value) in catalog.iter() {
        if key.as_bytes() == b"StructTreeRoot"
            && let Some(tree) = tree.take()
        {
            written.insert(key.clone(), Object::Dictionary(tree));
            continue;
        }
        let value = match (key.as_bytes(), value) {
            (b"PieceInfo", _) => continue,
            (b"NeedsRendering", _) if without_xfa => continue,
            (b"AcroForm", Object::Dictionary(form)) if without_xfa => {
                Object::Dictionary(xfa::without_xfa(form))
            }
            _ => value.clone(),
        };
        written.insert(key.clone(), carry(assembly, document, &value, 0)?);
    }
    assembly
        .place(placed, Object::Dictionary(written))
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    Ok(placed)
}

/// The slots a redaction's replaced and copied objects take, taken before any object is built.
struct Slots<'a> {
    /// Each object to build, the slot it goes into, and the page it belongs to.
    replacements: Vec<(ObjectId, Owned<'a>, usize)>,
    /// Per page, the objects copied for it and the slots of their copies.
    private: Vec<HashMap<ObjectId, ObjectId>>,
    /// Per page, the slot each of its form edits was given.
    forms: Vec<Vec<ObjectId>>,
    /// Per page, the slot of each of its cleared images.
    images: Vec<Vec<ObjectId>>,
    /// Per page, the shadings and patterns it destroys data of in their own place, and their
    /// slots.
    located: Vec<HashMap<ObjectId, ObjectId>>,
    /// Each object holding a direct entry a page replaces in its place, and its slot (ADR 3869).
    holders: HashMap<ObjectId, ObjectId>,
}

/// Takes a slot for every image and form the removal destroyed or edited, replacing an owned
/// object's own and reserving a fresh one for a copy.
fn reserve_slots<'a>(
    assembly: &mut Assembly<'_>,
    applied: &'a [AppliedPage],
) -> Result<Slots<'a>, Refusal> {
    // An object the redacted page **owns** is replaced the same way the page is: its slot is
    // reserved before the closure walk, so `copy_closure` short-circuits on it and the original
    // samples or marks are reached from nowhere and never copied — which is what makes the
    // destruction a destruction rather than the file still holding what was removed behind a new
    // object. A **shared** object cannot be replaced, because another page's placement draws it
    // and that placement's marks are content the annotation did not identify; it is copied for
    // this page instead, below.
    // Two kinds of replacement, and the difference is whether the redacted page owns the object.
    //
    // An object it **owns** takes the original's slot: reserved before the closure walk, so
    // `copy_closure` short-circuits on it and the original samples or marks are reached from
    // nowhere and never copied — which is what makes the destruction a destruction rather than
    // the file still holding what was removed behind a new object. An object another page also
    // draws is **copied** instead, into a slot of its own, because that page's placement draws
    // marks the annotation did not identify (ADR 1196).
    //
    // Every slot is taken before any object is built, so a copy's own resources can name the
    // page's other copies: a form holding a nested shared form is the case that needs it, and
    // building in one pass would have left the nested copy reachable from nothing while the page
    // went on drawing the original.
    let mut replacements: Vec<(ObjectId, Owned<'a>, usize)> = Vec::new();
    let mut private: Vec<HashMap<ObjectId, ObjectId>> = Vec::with_capacity(applied.len());
    // The slot each of a page's form edits was given, so a stream naming a placement's own copy
    // of a form can name the slot it went into (ADR 1363).
    let mut form_slots: Vec<Vec<ObjectId>> = Vec::with_capacity(applied.len());
    let mut image_slots: Vec<Vec<ObjectId>> = Vec::with_capacity(applied.len());
    let mut located_slots: Vec<HashMap<ObjectId, ObjectId>> = Vec::with_capacity(applied.len());
    for (index, page) in applied.iter().enumerate() {
        let mut in_place = HashMap::new();
        for id in &page.located_in_place {
            let slot = assembly
                .replace(0, *id)
                .map_err(|error| Refusal::Assembly(error.to_string()))?;
            in_place.insert(*id, slot);
        }
        located_slots.push(in_place);
        let mut copies = HashMap::new();
        let mut replaced: Vec<(ObjectId, ObjectId)> = Vec::new();
        let mut slots = Vec::with_capacity(page.forms.len());
        let mut pictures = Vec::with_capacity(page.images.len());
        for image in &page.images {
            let slot = if image.private {
                assembly.reserve()
            } else {
                assembly.replace(0, image.id)
            }
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
            // A placement's own copy stands in for the image nowhere else, and a mask for no picture
            // but the one it was cleared for ([`masks_of`]).
            if !image.private {
                replaced.push((image.id, slot));
            } else if image.copy.is_none() && image.of.is_none() {
                copies.insert(image.id, slot);
            }
            pictures.push(slot);
            replacements.push((slot, Owned::Image(image), index));
        }
        for form in &page.forms {
            let slot = if form.private {
                assembly.reserve()
            } else {
                assembly.replace(0, form.id)
            }
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
            // A placement's own copy stands in for the form nowhere else: only the placements
            // that name it draw it, and every other reference keeps reaching the form.
            if form.private && !form.placement_copy {
                copies.insert(form.id, slot);
            } else if !form.private {
                replaced.push((form.id, slot));
            }
            slots.push(slot);
            replacements.push((slot, Owned::Form(form), index));
        }
        // An object replaced in place that reaches one of the page's copies — a form the page
        // owns holding a nested form another page draws — is named by its slot when the page's
        // resources are carried: `privatise` would otherwise rebuild it from the producer's
        // object, covered marks included, because it reaches a copy (ADR 3861).
        if !copies.is_empty() {
            for (id, slot) in replaced {
                copies.entry(id).or_insert(slot);
            }
        }
        private.push(copies);
        form_slots.push(slots);
        image_slots.push(pictures);
    }
    // A holder another replacement already took — none of the redaction's own do — keeps its
    // entries as written, and the page's own resources still name its replacement.
    let mut holders = HashMap::new();
    for direct in applied.iter().flat_map(|page| &page.direct_in_place) {
        if holders.contains_key(&direct.holder) || assembly.copied(0, direct.holder).is_some() {
            continue;
        }
        let slot = assembly
            .replace(0, direct.holder)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
        holders.insert(direct.holder, slot);
    }
    Ok(Slots {
        replacements,
        private,
        forms: form_slots,
        images: image_slots,
        located: located_slots,
        holders,
    })
}

/// Builds a replaced page dictionary: the edited content, the surviving annotations, and every
/// other entry but [`STALE_PAGE_ENTRIES`] with its references carried into the output's
/// numbering.
///
/// Where the removal had to copy an object rather than replace it — a form or an image another
/// page's placement also draws — the page is also given a `/Resources` of its own, so that the
/// copies are what *this* page resolves its names to and every other page keeps the original.
fn build_page(
    assembly: &mut Assembly<'_>,
    document: &Document,
    page: &AppliedPage,
    carried: &Carried<'_>,
) -> Result<Object, Refusal> {
    let mut length = Dictionary::new();
    length.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(page.content.len()).unwrap_or(i64::MAX)),
    );
    let content = Object::Stream(Arc::new(Stream {
        dict: length,
        data: pdf_syntax::SharedBytes::from(page.content.as_slice()),
        decryption_failed: false,
    }));
    let content_id = assembly
        .add(content)
        .map_err(|error| Refusal::Assembly(error.to_string()))?;

    let original = document.get(page.page_id);
    let Some(source) = original.as_dict() else {
        return Err(Refusal::Assembly(format!(
            "page object {} is not a dictionary",
            page.page_id.number
        )));
    };

    let surviving = surviving_annotations(assembly, document, source, page)?;
    let mut dict = Dictionary::new();
    let restated = !carried.private.is_empty()
        || !page.states.is_empty()
        || !page.overlays.is_empty()
        || carried.names();
    for (key, value) in source.iter() {
        let skipped = matches!(key.as_bytes(), b"Contents" | b"Annots")
            || STALE_PAGE_ENTRIES.contains(&key.as_bytes())
            || (key.as_bytes() == b"VP" && page.viewports.is_some())
            || (key.as_bytes() == b"Resources" && restated);
        if skipped {
            continue;
        }
        dict.insert(key.clone(), carry(assembly, document, value, 0)?);
    }
    if let Some(viewports) = &page.viewports {
        let value = carry(assembly, document, &viewports.value, 0)?;
        dict.insert(Name::new(&b"VP"[..]), value);
    }
    dict.insert(Name::new(&b"Contents"[..]), Object::Reference(content_id));
    if restated {
        // §7.7.3.3 lets a page state its own `/Resources`, and §7.7.3.4's inheritance is what
        // `Page::resources` has already resolved — so writing the effective dictionary here is
        // the same resources the producer's page had, with the copied objects substituted and
        // any graphics state the edited content names added.
        let stated = with_states(document, &page.resources, &page.states);
        let stated = overlay::with_overlays(document, stated, &page.overlays);
        let resources = carried.resources(assembly, document, &stated)?;
        dict.insert(Name::new(&b"Resources"[..]), resources);
    }
    if let Some(annots) = surviving {
        dict.insert(Name::new(&b"Annots"[..]), annots);
    }
    Ok(Object::Dictionary(dict))
}

/// A resource dictionary with graphics state parameter dictionaries added to its `/ExtGState`.
///
/// Built in the source document's terms, before [`privatise`] carries it, so an `/ExtGState`
/// held by reference is read and restated as a direct dictionary holding every entry it had and
/// the added ones — the original object is left for whatever else names it.
fn with_states(
    document: &Document,
    resources: &Dictionary,
    states: &[(Vec<u8>, Dictionary)],
) -> Dictionary {
    if states.is_empty() {
        return resources.clone();
    }
    let mut table = document
        .get_key(resources, "ExtGState")
        .as_dict()
        .cloned()
        .unwrap_or_default();
    for (name, state) in states {
        table.insert(
            Name::new(name.as_slice()),
            Object::Dictionary(state.clone()),
        );
    }
    let mut out = resources.clone();
    out.insert(Name::new(&b"ExtGState"[..]), Object::Dictionary(table));
    out
}

/// What a replaced page or form carries its resources with: the objects copied for the page, and
/// the new objects its edited stream names (ADR 1363).
struct Carried<'a> {
    /// The objects copied for the page, by the original's number.
    private: &'a HashMap<ObjectId, ObjectId>,
    /// Form copies named in `/XObject`, with their slots.
    named: &'a [(Vec<u8>, ObjectId)],
    /// Shading and pattern entries given their placed replacements.
    overrides: &'a [(located::Category, Vec<u8>, Object)],
    /// Graphics states establishing a soft mask on a group's copy: the new name, the producer's
    /// `/ExtGState` entry, and the copy's slot.
    masks: &'a [(Vec<u8>, Object, ObjectId)],
}

impl Carried<'_> {
    /// Whether the edited stream names anything new, so its resources are written afresh.
    fn names(&self) -> bool {
        !self.named.is_empty() || !self.overrides.is_empty() || !self.masks.is_empty()
    }

    /// A stream's resources, carried into the output with the page's copies substituted, the
    /// replaced entries replaced and the new names added.
    ///
    /// `stated` is in the source document's terms; every subdictionary a name is added to or
    /// taken from is written direct first, so the change is made on this stream's own copy and
    /// the producer's subdictionary is left for whatever else names it.
    fn resources(
        &self,
        assembly: &mut Assembly<'_>,
        document: &Document,
        stated: &Dictionary,
    ) -> Result<Object, Refusal> {
        let mut stated = without_overridden(document, stated, self.overrides);
        for (category, needed) in [
            ("XObject", !self.named.is_empty()),
            ("ExtGState", !self.masks.is_empty()),
        ] {
            if needed {
                let table = document
                    .get_key(&stated, category)
                    .as_dict()
                    .cloned()
                    .unwrap_or_default();
                stated.insert(Name::new(category.as_bytes()), Object::Dictionary(table));
            }
        }
        let resources = privatise(
            assembly,
            document,
            &Object::Dictionary(stated),
            self.private,
        )?;
        let resources = with_overrides(name_forms(resources, self.named), self.overrides);
        let Object::Dictionary(mut resources) = resources else {
            return Ok(resources);
        };
        if !self.masks.is_empty() {
            let mut table = match resources.get("ExtGState") {
                Some(Object::Dictionary(table)) => table.clone(),
                _ => Dictionary::new(),
            };
            for (name, state, slot) in self.masks {
                table.insert(
                    Name::new(name.as_slice()),
                    mask_state(assembly, document, state, *slot, self.private)?,
                );
            }
            resources.insert(Name::new(&b"ExtGState"[..]), Object::Dictionary(table));
        }
        Ok(Object::Dictionary(resources))
    }
}

/// The producer's graphics state dictionary restated with its soft mask's group the copy in
/// `slot`: every entry carried, and in `/SMask` every entry but `/G` (§11.6.5.1).
fn mask_state(
    assembly: &mut Assembly<'_>,
    document: &Document,
    state: &Object,
    slot: ObjectId,
    private: &HashMap<ObjectId, ObjectId>,
) -> Result<Object, Refusal> {
    let resolved = document.resolve(state);
    let mut out = Dictionary::new();
    for (key, value) in resolved.as_dict().into_iter().flat_map(Dictionary::iter) {
        if key.as_bytes() == b"SMask" {
            let mask = document.resolve(value);
            let mut restated = Dictionary::new();
            for (entry, item) in mask.as_dict().into_iter().flat_map(Dictionary::iter) {
                let carried = if entry.as_bytes() == b"G" {
                    Object::Reference(slot)
                } else {
                    privatise(assembly, document, item, private)?
                };
                restated.insert(entry.clone(), carried);
            }
            out.insert(key.clone(), Object::Dictionary(restated));
        } else {
            out.insert(key.clone(), privatise(assembly, document, value, private)?);
        }
    }
    Ok(Object::Dictionary(out))
}

/// A stream's mask states paired with the slots their groups' copies were given.
fn slotted_masks(
    masks: &AddedMasks,
    slots: Option<&Vec<ObjectId>>,
) -> Vec<(Vec<u8>, Object, ObjectId)> {
    masks
        .iter()
        .filter_map(|(name, state, index)| {
            slots
                .and_then(|slots| slots.get(*index))
                .map(|slot| (name.clone(), state.clone(), *slot))
        })
        .collect()
}

/// A producer's object and the slot the output writes for it, the copy or the object itself.
type SlotMap = HashMap<ObjectId, ObjectId>;

/// Each page's destructions of located shading data, placed once and named by every resource
/// dictionary on the page that gives one of its entries the replacement (ADR 1363).
fn place_located(
    assembly: &mut Assembly<'_>,
    document: &Document,
    applied: &[AppliedPage],
    (private, in_place): (&[SlotMap], &[SlotMap]),
) -> Result<Vec<HashMap<located::Key, Object>>, Refusal> {
    let mut out = Vec::with_capacity(applied.len());
    for (index, page) in applied.iter().enumerate() {
        let copies = private.get(index).cloned().unwrap_or_default();
        let own = in_place.get(index);
        let mut placed = HashMap::new();
        for (key, built) in &page.names.located {
            // A replacement taking the producer's object's own place fills the slot reserved for
            // it, so every reference to the producer's reaches the destroyed data (ADR 3861).
            if let (located::Key::Object(id), located::Built::New(inner)) = (key, built)
                && let Some(slot) = own.and_then(|own| own.get(id))
            {
                let object = place_built(assembly, document, inner, &copies)?;
                assembly
                    .place(*slot, object)
                    .map_err(|error| Refusal::Assembly(error.to_string()))?;
                placed.insert(key.clone(), Object::Reference(*slot));
                continue;
            }
            placed.insert(
                key.clone(),
                place_built(assembly, document, built, &copies)?,
            );
        }
        out.push(placed);
    }
    Ok(out)
}

/// Each object holding a direct entry a page replaces in its place, restated: the replacement in
/// the entry's place and every other entry carried as the producer wrote it, so the producer's
/// streams the entry named are reached from nowhere (ADR 3869).
fn place_holders(
    assembly: &mut Assembly<'_>,
    document: &Document,
    applied: &[AppliedPage],
    holders: &HashMap<ObjectId, ObjectId>,
    placed: &[HashMap<located::Key, Object>],
) -> Result<(), Refusal> {
    let mut ordered: Vec<(&ObjectId, &ObjectId)> = holders.iter().collect();
    ordered.sort_unstable_by_key(|(holder, _)| holder.number);
    for (holder, slot) in ordered {
        let entries: Vec<(&[Vec<u8>], &Object)> = applied
            .iter()
            .zip(placed)
            .flat_map(|(page, placed)| {
                page.direct_in_place
                    .iter()
                    .filter(|direct| direct.holder == *holder)
                    .filter_map(|direct| {
                        placed
                            .get(&direct.key)
                            .map(|object| (direct.path.as_slice(), object))
                    })
            })
            .collect();
        let object = restated_holder(assembly, document, &document.get(*holder), &entries)?;
        assembly
            .place(*slot, object)
            .map_err(|error| Refusal::Assembly(error.to_string()))?;
    }
    Ok(())
}

/// `value` carried into the output with each entry at one of `entries`' paths written as its
/// object; the dictionaries along a path are direct, by how [`undrawn::DirectEntry`] is found.
fn restated_holder(
    assembly: &mut Assembly<'_>,
    document: &Document,
    value: &Object,
    entries: &[(&[Vec<u8>], &Object)],
) -> Result<Object, Refusal> {
    let Object::Dictionary(dict) = value else {
        return carry(assembly, document, value, 0);
    };
    let mut out = Dictionary::new();
    for (key, item) in dict.iter() {
        let below: Vec<(&[Vec<u8>], &Object)> = entries
            .iter()
            .filter_map(|(path, object)| match path.split_first() {
                Some((first, rest)) if first.as_slice() == key.as_bytes() => Some((rest, *object)),
                _ => None,
            })
            .collect();
        let restated = if let Some((_, object)) = below.iter().find(|(rest, _)| rest.is_empty()) {
            (*object).clone()
        } else if below.is_empty() {
            carry(assembly, document, item, 0)?
        } else {
            restated_holder(assembly, document, item, &below)?
        };
        out.insert(key.clone(), restated);
    }
    Ok(Object::Dictionary(out))
}

/// A stream's overridden entries paired with the placed replacements.
fn resolved(
    overrides: &Overrides,
    placed: Option<&HashMap<located::Key, Object>>,
) -> Vec<(located::Category, Vec<u8>, Object)> {
    overrides
        .iter()
        .filter_map(|(category, name, key)| {
            placed
                .and_then(|placed| placed.get(key))
                .map(|object| (*category, name.clone(), object.clone()))
        })
        .collect()
}

/// A resource dictionary with the overridden entries taken out of their categories, written
/// direct, in the source document's terms (like [`with_states`]), so that nothing carried names
/// the producer's object under them.
fn without_overridden(
    document: &Document,
    resources: &Dictionary,
    overrides: &[(located::Category, Vec<u8>, Object)],
) -> Dictionary {
    let mut out = resources.clone();
    for category in [
        located::Category::Shading,
        located::Category::Pattern,
        located::Category::Group,
    ] {
        let names: Vec<&[u8]> = overrides
            .iter()
            .filter(|(known, _, _)| *known == category)
            .map(|(_, name, _)| name.as_slice())
            .collect();
        if names.is_empty() {
            continue;
        }
        let stated = document.get_key(resources, category.key());
        let mut table = Dictionary::new();
        for (name, entry) in stated.as_dict().into_iter().flat_map(Dictionary::iter) {
            if !names.contains(&name.as_bytes()) {
                table.insert(name.clone(), entry.clone());
            }
        }
        out.insert(
            Name::new(category.key().as_bytes()),
            Object::Dictionary(table),
        );
    }
    out
}

/// A carried resource dictionary with each overridden entry given its placed replacement.
fn with_overrides(resources: Object, overrides: &[(located::Category, Vec<u8>, Object)]) -> Object {
    let Object::Dictionary(mut resources) = resources else {
        return resources;
    };
    for (category, name, object) in overrides {
        let key = Name::new(category.key().as_bytes());
        let mut table = match resources.get(category.key()) {
            Some(Object::Dictionary(table)) => table.clone(),
            _ => Dictionary::new(),
        };
        table.insert(Name::new(name.as_slice()), object.clone());
        resources.insert(key, Object::Dictionary(table));
    }
    Object::Dictionary(resources)
}

/// Places a replacement built for located shading data: the producer's values carried into the
/// output's numbering, and each object of its own added and named by its new number.
fn place_built(
    assembly: &mut Assembly<'_>,
    document: &Document,
    built: &located::Built,
    private: &HashMap<ObjectId, ObjectId>,
) -> Result<Object, Refusal> {
    let entries = |assembly: &mut Assembly<'_>, entries: &[(Name, located::Built)]| {
        let mut dict = Dictionary::new();
        for (key, value) in entries {
            dict.insert(
                key.clone(),
                place_built(assembly, document, value, private)?,
            );
        }
        Ok::<Dictionary, Refusal>(dict)
    };
    Ok(match built {
        located::Built::Source(value) => privatise(assembly, document, value, private)?,
        located::Built::Dict(values) => Object::Dictionary(entries(assembly, values)?),
        located::Built::Array(items) => Object::Array(
            (items
                .iter()
                .map(|item| place_built(assembly, document, item, private))
                .collect::<Result<Vec<_>, _>>()?)
            .into(),
        ),
        located::Built::Stream(values, data) => {
            let mut dict = entries(assembly, values)?;
            dict.insert(
                Name::new(&b"Length"[..]),
                Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
            );
            Object::Stream(Arc::new(Stream {
                dict,
                data: pdf_syntax::SharedBytes::from(data.as_slice()),
                decryption_failed: false,
            }))
        }
        located::Built::New(inner) => {
            let object = place_built(assembly, document, inner, private)?;
            Object::Reference(
                assembly
                    .add(object)
                    .map_err(|error| Refusal::Assembly(error.to_string()))?,
            )
        }
    })
}

/// The names a stream was given for copies of forms and of images, with the slots the copies went
/// into.
fn slotted(
    (forms, form_slots): (&AddedForms, Option<&Vec<ObjectId>>),
    (images, page): (&AddedImages, &AppliedPage),
    image_slots: &[ObjectId],
) -> Vec<(Vec<u8>, ObjectId)> {
    let forms = forms.iter().filter_map(|(name, index)| {
        let slot = form_slots?.get(*index)?;
        Some((name.clone(), *slot))
    });
    let images = images.iter().filter_map(|(name, id, copy)| {
        let drawn = |image: &ClearedImage| (image.id, image.copy) == (*id, Some(*copy));
        let index = page.images.iter().position(drawn)?;
        Some((name.clone(), *image_slots.get(index)?))
    });
    forms.chain(images).collect()
}

/// The masks cleared for the picture `image`, by the producer's mask and the slot of the one the
/// written picture names.
fn masks_of(
    image: &ClearedImage,
    page: &AppliedPage,
    slots: &[ObjectId],
) -> Vec<(ObjectId, ObjectId)> {
    page.images
        .iter()
        .zip(slots)
        .filter(|(mask, _)| mask.of == Some((image.id, image.copy)))
        .map(|(mask, slot)| (mask.id, *slot))
        .collect()
}

/// A carried resource dictionary with each form copy named in its `/XObject`, by the output slot
/// the copy was given (ADR 1363).
fn name_forms(resources: Object, named: &[(Vec<u8>, ObjectId)]) -> Object {
    let Object::Dictionary(mut resources) = resources else {
        return resources;
    };
    if named.is_empty() {
        return Object::Dictionary(resources);
    }
    let mut table = match resources.get("XObject") {
        Some(Object::Dictionary(table)) => table.clone(),
        _ => Dictionary::new(),
    };
    for (name, slot) in named {
        table.insert(Name::new(name.as_slice()), Object::Reference(*slot));
    }
    resources.insert(Name::new(&b"XObject"[..]), Object::Dictionary(table));
    Object::Dictionary(resources)
}

/// Carries a value into the output, copying every object on the path to a privately replaced one.
///
/// A dictionary that *reaches* a replaced object is itself shared — the page's `/XObject`
/// subdictionary is the usual one, a nested form's `/Resources` the next — so carrying it by
/// reference would point every other page at the copy. It is rebuilt instead, and everything that
/// reaches nothing replaced is carried by reference and shared as before, so the copying stops
/// where it stops mattering.
///
/// Which objects reach a replaced one is decided once for the value, over every object it reaches
/// ([`reaching`]), and each such object is copied once and named by every path to it, so a graph
/// whose paths multiply — an array naming the next array twice, thirty deep — costs its objects
/// rather than its paths (review 2500's W06, ADR 6057).
fn privatise(
    assembly: &mut Assembly<'_>,
    document: &Document,
    value: &Object,
    private: &HashMap<ObjectId, ObjectId>,
) -> Result<Object, Refusal> {
    let mut privatising = Privatising {
        document,
        private,
        reaching: reaching(document, value, private),
        copies: HashMap::new(),
    };
    privatising.carry(assembly, value, 0)
}

/// One [`privatise`]: the objects that reach a replaced one, and the copy made of each.
struct Privatising<'d, 'p> {
    document: &'d Document,
    private: &'p HashMap<ObjectId, ObjectId>,
    /// Every object reachable from the value carried from which a replaced object is reachable.
    reaching: HashSet<ObjectId>,
    /// Each of [`Self::reaching`] copied so far, by its output slot, reserved before its value is
    /// carried so that a cycle back to it names the copy.
    copies: HashMap<ObjectId, ObjectId>,
}

impl Privatising<'_, '_> {
    /// `value` carried, `hops` the references followed to reach it. A copy is made only of an
    /// object in [`Self::reaching`]; past [`MAX_DEPTH`] references the value is dropped, never
    /// carried by reference, because the original it would name is the graph the copy replaces.
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the assembly cannot number, fill or copy an object the value
    /// needs: the redaction refuses rather than write a null where retained content stood.
    fn carry(
        &mut self,
        assembly: &mut Assembly<'_>,
        value: &Object,
        hops: usize,
    ) -> Result<Object, Refusal> {
        Ok(match value {
            Object::Reference(id) => {
                if let Some(placed) = self.private.get(id) {
                    return Ok(Object::Reference(*placed));
                }
                if !self.reaching.contains(id) {
                    return carry(assembly, self.document, value, 0);
                }
                if let Some(copy) = self.copies.get(id) {
                    return Ok(Object::Reference(*copy));
                }
                if hops >= MAX_DEPTH {
                    return Ok(Object::Null);
                }
                let slot = assembly
                    .reserve()
                    .map_err(|error| Refusal::Assembly(error.to_string()))?;
                self.copies.insert(*id, slot);
                let object = self.document.get(*id);
                let copy = self.carry(assembly, &object, hops.saturating_add(1))?;
                assembly
                    .place(slot, copy)
                    .map_err(|error| Refusal::Assembly(error.to_string()))?;
                Object::Reference(slot)
            }
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.carry(assembly, item, hops))
                    .collect::<Result<_, _>>()?,
            ),
            Object::Dictionary(dict) => {
                let mut out = Dictionary::new();
                for (key, entry) in dict.iter() {
                    out.insert(key.clone(), self.carry(assembly, entry, hops)?);
                }
                Object::Dictionary(out)
            }
            Object::Stream(stream) => {
                let mut out = Dictionary::new();
                // Out of the source's §7.6 encryption, so out of its `/Crypt` stage too (ADR 3685).
                let dict =
                    pdf_syntax::serialize::carried_stream_dictionary(self.document, &stream.dict);
                for (key, entry) in dict.iter() {
                    out.insert(key.clone(), self.carry(assembly, entry, hops)?);
                }
                Object::Stream(Arc::new(Stream {
                    dict: out,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }))
            }
            other => other.clone(),
        })
    }
}

/// Every object reachable from `value` from which an object in `private` is reachable.
///
/// One walk forward over what `value` reaches, each object entered once and a replaced object not
/// entered at all, recording who names whom; then one walk back from the replaced objects it met.
/// Both are linear in the objects and references met, and neither has a depth at which it answers
/// "reaches nothing" — the answer that would carry the original graph into this page's closure
/// (review 2500's W06, ADR 6057).
fn reaching(
    document: &Document,
    value: &Object,
    private: &HashMap<ObjectId, ObjectId>,
) -> HashSet<ObjectId> {
    let mut named_by: HashMap<ObjectId, Vec<ObjectId>> = HashMap::new();
    let mut seen: HashSet<ObjectId> = HashSet::new();
    let mut pending: Vec<ObjectId> = Vec::new();
    references_in(value, &mut pending, 0);
    let mut found = Vec::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) || private.contains_key(&id) {
            continue;
        }
        found.clear();
        references_in(&document.get(id), &mut found, 0);
        for &next in &found {
            named_by.entry(next).or_default().push(id);
        }
        pending.extend_from_slice(&found);
    }
    let mut reaching: HashSet<ObjectId> = seen
        .iter()
        .filter(|id| private.contains_key(id))
        .copied()
        .collect();
    let mut back: Vec<ObjectId> = reaching.iter().copied().collect();
    while let Some(id) = back.pop() {
        for &by in named_by.get(&id).into_iter().flatten() {
            if reaching.insert(by) {
                back.push(by);
            }
        }
    }
    reaching
}

/// Every reference a direct value holds, a stream's dictionary included, nested direct values to
/// [`MAX_DEPTH`] (the parser's own nesting bound is far below it).
fn references_in(value: &Object, out: &mut Vec<ObjectId>, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    let next = depth.saturating_add(1);
    match value {
        Object::Reference(id) => out.push(*id),
        Object::Array(items) => {
            for item in items.iter() {
                references_in(item, out, next);
            }
        }
        Object::Dictionary(dict) => {
            for (_key, entry) in dict.iter() {
                references_in(entry, out, next);
            }
        }
        Object::Stream(stream) => {
            for (_key, entry) in stream.dict.iter() {
                references_in(entry, out, next);
            }
        }
        _ => {}
    }
}

/// Builds a form `XObject`'s replacement stream: its own content with the region's marks cut out,
/// under the dictionary the producer wrote (§8.10.2 Table 93) with the encoding restated and
/// [`STALE_FORM_ENTRIES`] dropped, and [`PROXY_ENTRIES`], through which a reader would draw again what
/// was marked.
///
/// Every other entry — `/BBox`, `/Matrix`, `/Resources`, `/Group` — describes the form and still
/// does: what changed is the marks its content draws, not the space it draws them in. The
/// private data and the date that called it current described the marks (ADR 3717).
fn build_form(
    assembly: &mut Assembly<'_>,
    document: &Document,
    form: &FormEdit,
    carried: &Carried<'_>,
) -> Result<Object, Refusal> {
    let object = document.get(form.id);
    let source = object.as_stream().ok_or_else(|| {
        Refusal::Assembly(format!(
            "form object {} is not a stream where its marks must be removed",
            form.id.number
        ))
    })?;
    let mut dict = Dictionary::new();
    let restated = !form.states.is_empty() || carried.names();
    if restated {
        // The resources the form's names were resolved in, its own or the page's, gain the
        // graphics states, form copies and replaced shadings its edited content names; written
        // on the form itself, so a form that inherited the page's names now states them.
        let resources = with_states(document, &form.resources, &form.states);
        let resources = carried.resources(assembly, document, &resources)?;
        dict.insert(Name::new(&b"Resources"[..]), resources);
    }
    for (key, value) in source.dict.iter() {
        match key.as_bytes() {
            // The producer's encoding is dropped and §7.3.8.2's `/Length` restated: the content
            // written here is the decoded stream with the region's marks cut out of it.
            b"Filter" | b"DecodeParms" | b"DP" | b"Length" => {}
            b"Resources" if restated => {}
            stale if STALE_FORM_ENTRIES.contains(&stale) => {}
            proxy if PROXY_ENTRIES.contains(&proxy) => {}
            _ => {
                dict.insert(
                    key.clone(),
                    privatise(assembly, document, value, carried.private)?,
                );
            }
        }
    }
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(form.content.len()).unwrap_or(i64::MAX)),
    );
    Ok(Object::Stream(Arc::new(Stream {
        dict,
        data: pdf_syntax::SharedBytes::from(form.content.as_slice()),
        decryption_failed: false,
    })))
}

/// Builds a cleared image's replacement stream: the destroyed samples re-encoded as `FlateDecode`,
/// under a dictionary describing them.
///
/// A **codec-free** image keeps the source dictionary — its grid, colour space, bit depth,
/// `/Decode`, colour key and masks — with references carried into the output's numbering (like
/// [`build_page`]'s entries), because the samples are still on the grid it describes; only the
/// encoding is replaced, and a mask it names is the cleared mask where the removal reached one.
/// An image whose samples a **codec's filter** delivered ([`Described::Filtered`]) keeps it the
/// same way, because those samples are the ones it describes (Table 87), with
/// `/BitsPerComponent` stated as the filter's depth. A `JPXDecode` image's own samples
/// ([`Described::Own`]) keep it too, restated where the codec had decided something
/// ([`own_dictionary`], ADRs 1333 and 1371).
fn build_cleared_image(
    assembly: &mut Assembly<'_>,
    document: &Document,
    image: &ClearedImage,
    private: &HashMap<ObjectId, ObjectId>,
) -> Result<Object, Refusal> {
    let mut dict = Dictionary::new();
    if let Described::Own { layout, own } = &image.written {
        own_dictionary(
            assembly,
            document,
            image,
            (*layout, own),
            private,
            &mut dict,
        )?;
    } else {
        let object = document.get(image.id);
        let source = object.as_stream().ok_or_else(|| {
            Refusal::Assembly(format!(
                "image object {} is not a stream at clearing time",
                image.id.number
            ))
        })?;
        for (key, value) in source.dict.iter() {
            match key.as_bytes() {
                // The old encoding is dropped and §7.3.8.2's /Length re-stated for the new bytes;
                // /Filter becomes the one filter this writer emits. Every other entry is carried
                // unchanged, because the samples are still on the grid it describes.
                //
                // **§8.9.5.4's /Alternates goes with them** (ADR 1248). The entry is the only
                // route to a variant — "an array of alternate image dictionaries specifying
                // variant representations of the base image" — and §8.9.5.4's own selection runs
                // from the base image's array, so a base that states none is the image every
                // reader draws, printing included. Dropping the key leaves the alternates
                // reached from nowhere on this page, and the closure walk below copies only what
                // is reached, so a variant of the destroyed portion is not in the output at all:
                // §12.5.6.23's "remove all traces of the specified content", by removal rather
                // than by the re-encoding of somebody else's grid this writer cannot do. Where
                // the image is another page's too it is copied rather than replaced (ADR 1196),
                // and that page keeps its own base and its own variants — the same position that
                // page's un-destroyed samples are already in.
                b"Filter" | b"DecodeParms" | b"DP" | b"Length" | b"Alternates" => {}
                key if STALE_IMAGE_ENTRIES.contains(&key) => {}
                _ => {
                    dict.insert(key.clone(), privatise(assembly, document, value, private)?);
                }
            }
        }
        if let Described::Filtered { bits } = image.written {
            // Table 87: `/BitsPerComponent` "shall be consistent with the size of the data
            // samples that the filter delivers", and those are the samples now written.
            dict.insert(
                Name::new(&b"BitsPerComponent"[..]),
                Object::Integer(i64::try_from(bits).unwrap_or(i64::MAX)),
            );
        }
    }
    if let Some(grid) = image.grid {
        for (key, side) in [("Width", grid.width), ("Height", grid.height)] {
            dict.insert(
                Name::new(key.as_bytes()),
                Object::Integer(i64::try_from(side).unwrap_or(i64::MAX)),
            );
        }
    }
    let filter: &[u8] = match &image.written {
        Described::Own { own, .. } if own.written_as_jpx() => b"JPXDecode",
        _ => b"FlateDecode",
    };
    dict.insert(Name::new(&b"Filter"[..]), Object::Name(Name::new(filter)));
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(image.encoded.len()).unwrap_or(i64::MAX)),
    );
    Ok(Object::Stream(Arc::new(Stream {
        dict,
        data: pdf_syntax::SharedBytes::from(image.encoded.as_slice()),
        decryption_failed: false,
    })))
}

/// States a `DeviceGray` soft-mask image's grid in its dictionary (§8.9.5.1 Table 87, Table 143):
/// its type, its size, its colour space and its depth.
fn grey_dictionary(dict: &mut Dictionary, layout: ImageLayout) {
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XObject"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Image"[..])),
    );
    dict.insert(
        Name::new(&b"Width"[..]),
        Object::Integer(i64::try_from(layout.width).unwrap_or(i64::MAX)),
    );
    dict.insert(
        Name::new(&b"Height"[..]),
        Object::Integer(i64::try_from(layout.height).unwrap_or(i64::MAX)),
    );
    dict.insert(
        Name::new(&b"ColorSpace"[..]),
        Object::Name(Name::new(&b"DeviceGray"[..])),
    );
    dict.insert(
        Name::new(&b"BitsPerComponent"[..]),
        Object::Integer(i64::try_from(layout.bits).unwrap_or(i64::MAX)),
    );
}

/// A [`Described::Own`] image's dictionary: the source's, with what the codec decided restated
/// for the `FlateDecode` stream that now carries its samples (ADRs 1333, 1371).
///
/// Every entry that described the samples still does, because they are the same integers in
/// the same colour space, and is carried: a stated `/ColorSpace`, `/Intent`, `/Interpolate`, a
/// colour-key `/Mask` whose ranges are in their domain, the `/SMask` and `/Mask` streams (named
/// again in the output's numbering, the cleared copies where the removal reached them). What
/// the codec had decided and a `FlateDecode` stream must state is restated: the depth, the
/// `/Decode` pairs at that depth ([`widened_decode`]), the colour space where it was the
/// codestream's — an ICC profile carried into an `ICCBased` stream of its own — and Table 87's
/// opacity channel as the soft-mask image the table has the processor create, whose presence
/// makes the source's `/SMask` and `/Mask` entries ones §11.6.4.3 has it override, so they are
/// dropped.
fn own_dictionary(
    assembly: &mut Assembly<'_>,
    document: &Document,
    image: &ClearedImage,
    (layout, own): (ImageLayout, &OwnRaster),
    private: &HashMap<ObjectId, ObjectId>,
    dict: &mut Dictionary,
) -> Result<(), Refusal> {
    let object = document.get(image.id);
    let source = object.as_stream().ok_or_else(|| {
        Refusal::Assembly(format!(
            "image object {} is not a stream at clearing time",
            image.id.number
        ))
    })?;
    let stated = own.space == pdf_model::image::JpxSpace::Stated;
    for (key, value) in source.dict.iter() {
        let dropped = match key.as_bytes() {
            b"Filter" | b"DecodeParms" | b"DP" | b"Length" | b"Alternates"
            | b"BitsPerComponent" | b"Decode" => true,
            key if STALE_IMAGE_ENTRIES.contains(&key) => true,
            b"SMaskInData" => !own.written_as_jpx(),
            b"ColorSpace" => !stated,
            b"SMask" | b"Mask" => image.opacity.is_some(),
            _ => false,
        };
        if !dropped {
            dict.insert(key.clone(), privatise(assembly, document, value, private)?);
        }
    }
    let space = match &own.space {
        pdf_model::image::JpxSpace::Stated => None,
        pdf_model::image::JpxSpace::Gray => Some(Object::Name(Name::new(&b"DeviceGray"[..]))),
        pdf_model::image::JpxSpace::Rgb => Some(Object::Name(Name::new(&b"DeviceRGB"[..]))),
        pdf_model::image::JpxSpace::Cmyk => Some(Object::Name(Name::new(&b"DeviceCMYK"[..]))),
        pdf_model::image::JpxSpace::Lab { white } => {
            // §8.6.5.4's `Lab`, under the white point of the codestream's illuminant and the
            // range its CIELab samples were delivered over (ADRs 1383, 1713).
            let mut parameters = Dictionary::new();
            parameters.insert(Name::new(&b"WhitePoint"[..]), reals(white));
            parameters.insert(
                Name::new(&b"Range"[..]),
                reals(&[-128.0, 127.0, -128.0, 127.0]),
            );
            Some(Object::Array(
                vec![
                    Object::Name(Name::new(&b"Lab"[..])),
                    Object::Dictionary(parameters),
                ]
                .into(),
            ))
        }
        pdf_model::image::JpxSpace::Icc(profile) => {
            // §8.6.5.5: an `ICCBased` space is an array of the name and a stream whose `/N` is
            // the component count, holding the profile the codestream carried.
            let mut header = Dictionary::new();
            header.insert(
                Name::new(&b"N"[..]),
                Object::Integer(i64::try_from(layout.components).unwrap_or(i64::MAX)),
            );
            let placed = add_raw_stream(assembly, header, profile)?;
            Some(Object::Array(
                vec![
                    Object::Name(Name::new(&b"ICCBased"[..])),
                    Object::Reference(placed),
                ]
                .into(),
            ))
        }
    };
    if let Some(space) = space {
        dict.insert(Name::new(&b"ColorSpace"[..]), space);
    }
    if own.written_as_jpx() {
        deep::describe(own, dict);
        return Ok(());
    }
    dict.insert(
        Name::new(&b"BitsPerComponent"[..]),
        Object::Integer(i64::try_from(own.bits).unwrap_or(i64::MAX)),
    );
    dict.insert(Name::new(&b"Decode"[..]), reals(&own.decode));
    if let Some(opacity) = &image.opacity {
        // `/SMaskInData` 2's multiplication is §11.6.5.2's pre-blending with the matte colour of
        // the space's zero: `c′ = 0 + α × (c − 0)`.
        let matte = own.premultiplied.then(|| vec![0.0; layout.components]);
        let placed = add_soft_mask(
            assembly,
            ImageLayout {
                components: 1,
                bits: own.bits,
                ..layout
            },
            opacity,
            &own.opacity_decode,
            matte.as_deref(),
        )?;
        dict.insert(Name::new(&b"SMask"[..]), Object::Reference(placed));
    }
    Ok(())
}

/// Numbers as a PDF array of reals.
fn reals(values: &[f32]) -> Object {
    Object::Array(
        values
            .iter()
            .map(|value| Object::Real(f64::from(*value)))
            .collect(),
    )
}

/// Adds §7.4.9's opacity channel as the soft-mask image Table 87 names: `DeviceGray` on the
/// `layout` it was cleared on, under `FlateDecode`, with Table 143's `/Decode` and, where the
/// colour was multiplied by it, Table 144's `/Matte`.
fn add_soft_mask(
    assembly: &mut Assembly<'_>,
    layout: ImageLayout,
    encoded: &[u8],
    decode: &[f32],
    matte: Option<&[f32]>,
) -> Result<ObjectId, Refusal> {
    let mut mask = Dictionary::new();
    grey_dictionary(&mut mask, layout);
    mask.insert(Name::new(&b"Decode"[..]), reals(decode));
    if let Some(matte) = matte {
        mask.insert(Name::new(&b"Matte"[..]), reals(matte));
    }
    add_stream(assembly, mask, encoded)
}

/// Adds a `FlateDecode` stream whose data is already encoded, stating its filter and length.
fn add_stream(
    assembly: &mut Assembly<'_>,
    mut dict: Dictionary,
    encoded: &[u8],
) -> Result<ObjectId, Refusal> {
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    add_raw_stream(assembly, dict, encoded)
}

/// Adds a stream holding `data` as it stands, stating its length.
fn add_raw_stream(
    assembly: &mut Assembly<'_>,
    mut dict: Dictionary,
    data: &[u8],
) -> Result<ObjectId, Refusal> {
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
    );
    assembly
        .add(Object::Stream(Arc::new(Stream {
            dict,
            data: pdf_syntax::SharedBytes::from(data),
            decryption_failed: false,
        })))
        .map_err(|error| Refusal::Assembly(error.to_string()))
}

/// The page's annotations with every `/Redact` removed, and every one the region took with it
/// (`traces`), carried into the output — or `None` where none survive, so the entry is dropped
/// rather than left empty.
fn surviving_annotations(
    assembly: &mut Assembly<'_>,
    document: &Document,
    page: &Dictionary,
    applied: &AppliedPage,
) -> Result<Option<Object>, Refusal> {
    let Some(items) = document
        .get_key(page, "Annots")
        .as_array()
        .map(<[Object]>::to_vec)
    else {
        return Ok(None);
    };
    let mut kept = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let resolved = document.resolve(item);
        let is_redact = resolved
            .as_dict()
            .and_then(|dict| document.get_key(dict, "Subtype").as_name().cloned())
            .is_some_and(|name| name.as_bytes() == b"Redact");
        let removed = match item.as_reference() {
            Some(id) => applied.removed.annotations.contains(&id),
            // Table 30 requires indirect references here; a direct annotation is read by the
            // same rule as an indirect one.
            None => applied.removed.direct.contains(&index),
        };
        if !is_redact && !removed {
            kept.push(carry(assembly, document, item, 0)?);
        }
    }
    Ok((!kept.is_empty()).then_some(Object::Array(kept.into())))
}

/// One value with every reference copied into the assembly and restated in the output's
/// numbering — the built page's entries, whose references must already be the output's.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the assembly cannot copy an object the value names: the redaction
/// refuses rather than write a null where retained content stood (review 2315 E08, ADR 6478).
fn carry(
    assembly: &mut Assembly<'_>,
    document: &Document,
    value: &Object,
    depth: usize,
) -> Result<Object, Refusal> {
    if depth >= MAX_DEPTH {
        return Ok(Object::Null);
    }
    Ok(match value {
        Object::Reference(id) => {
            // A reference to an object already placed — copied, or **replaced** by a reserved slot
            // (a redacted page, a cleared image) — maps to that slot without walking its source
            // value. Walking a replaced image's original dictionary would copy the codec resources
            // the replacement dropped back into the output: a `/JBIG2Globals` symbol dictionary is
            // the case that exposed this, and leaving it would be an orphan holding the original
            // bilevel image's bytes (principle 1, §12.5.6.23). A codec-free replacement stated its
            // resources inline, which is why the leak was latent until §7.4.7's globals stream.
            if let Some(mapped) = assembly.copied(0, *id) {
                return Ok(Object::Reference(mapped));
            }
            Object::Reference(
                copy_closure(assembly, document, *id, true)
                    .map_err(|error| Refusal::Assembly(error.to_string()))?,
            )
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| carry(assembly, document, item, depth.saturating_add(1)))
                .collect::<Result<_, _>>()?,
        ),
        Object::Dictionary(dict) => {
            let mut out = Dictionary::new();
            for (key, entry) in dict.iter() {
                out.insert(
                    key.clone(),
                    carry(assembly, document, entry, depth.saturating_add(1))?,
                );
            }
            Object::Dictionary(out)
        }
        other => other.clone(),
    })
}

#[cfg(test)]
mod copy_refusal_tests {
    //! A copy the assembly refuses is the redaction's refusal, never a null written where retained
    //! content stood (review 2315 E08, ADR 6478). An assembly holding no source refuses every copy
    //! it is asked for, which is how these reach the refusal a full assembly gives only past
    //! `u32::MAX` objects.

    use std::collections::HashMap;

    use pdf_syntax::object::Object;
    use pdf_syntax::serialize::Assembly;
    use pdf_syntax::{Document, Limits, ObjectId};

    use super::{carry, privatise};
    use crate::Refusal;

    /// A file of `objects`, numbered from 1 with object 1 the catalog, under a cross-reference
    /// table whose offsets are the ones written.
    fn file(objects: &[&str]) -> Document {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        Document::open_with_limits(bytes, Limits::DEFAULT).expect("the fixture opens")
    }

    /// The assembly's own sentence for a copy from the first source of an assembly holding none.
    fn refused_by_the_assembly(carried: &Result<Object, Refusal>) -> bool {
        matches!(carried, Err(Refusal::Assembly(why)) if why.starts_with("this assembly holds 0 sources"))
    }

    /// A reference inside a carried value whose object the assembly cannot copy refuses the
    /// value; the array is not carried with a null where the reference stood.
    #[test]
    fn a_reference_the_assembly_cannot_copy_refuses_the_value() {
        let document = file(&["<< /Type /Catalog >>", "<< /Kept true >>"]);
        let mut assembly = Assembly::new(Vec::new());
        let value =
            Object::Array(vec![Object::Integer(1), Object::Reference(ObjectId::new(2, 0))].into());
        let carried = carry(&mut assembly, &document, &value, 0);
        assert!(refused_by_the_assembly(&carried), "{carried:?}");
    }

    /// Object 2 reaches the replaced object 3, so it is copied privately; its `/Kept` entry
    /// reaches nothing replaced and is carried by reference, which the assembly refuses. The
    /// private copy is not placed holding a null for it.
    #[test]
    fn a_private_copy_whose_entry_cannot_be_carried_refuses_the_value() {
        let document = file(&[
            "<< /Type /Catalog >>",
            "<< /Replaced 3 0 R /Kept 4 0 R >>",
            "<< /Old true >>",
            "<< /Kept true >>",
        ]);
        let private = HashMap::from([(ObjectId::new(3, 0), ObjectId::new(9, 0))]);
        let mut assembly = Assembly::new(Vec::new());
        let value = Object::Reference(ObjectId::new(2, 0));
        let privatised = privatise(&mut assembly, &document, &value, &private);
        assert!(refused_by_the_assembly(&privatised), "{privatised:?}");
    }
}

#[cfg(test)]
mod font_reading_tests {
    //! A font's codes are read once per walk, however many `Tf` operators select it (review
    //! 2500's W15, ADR 8830). The instrument is the walk's own count of readings
    //! ([`super::Walk::font_readings`]), so what is counted is the work, not the time.

    use std::collections::HashMap;

    use pdf_model::Pages;
    use pdf_syntax::{Document, Limits};

    use std::fmt::Write as _;

    use super::{
        ImageLayout, MAX_WALKED, SAMPLES_A_BYTE, Walk, base_transform, clearing_work,
        interpret_allowed, map_box,
    };

    /// How many times the content selects the font before it shows one string.
    const SELECTIONS: usize = 20_000;

    /// A one-page file whose content selects `/F1` [`SELECTIONS`] times, then shows `(A)`; `font`
    /// is what `/Resources /Font /F1` holds, and objects from 4 on are `extra`.
    fn file(font: &str, extra: &[&str]) -> Document {
        let mut content = String::from("BT\n");
        for _ in 0..SELECTIONS {
            content.push_str("/F1 12 Tf\n");
        }
        content.push_str("72 700 Td (A) Tj\nET\n");
        let stream = format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        );
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
             /Resources << /Font << /F1 {font} >> >> >>"
        );
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            page,
            stream,
        ];
        objects.extend(extra.iter().map(|object| (*object).to_owned()));
        assembled(&objects)
    }

    /// A file of `objects`, numbered from 1, the first its catalogue.
    fn assembled(objects: &[String]) -> Document {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        Document::open_with_limits(bytes, Limits::DEFAULT).expect("the fixture opens")
    }

    /// How many times one walk of page 1, under a region over the shown string, read a font's
    /// codes.
    fn readings(document: &Document) -> usize {
        walked(document, |walk| walk.font_readings).expect("the page is walked")
    }

    /// What `asked` answers of a walk of page 1, once it is over.
    fn walked(document: &Document, asked: impl Fn(&Walk<'_>) -> usize) -> Result<usize, String> {
        walked_under(document, &[[60.0, 690.0, 100.0, 720.0]], asked)
    }

    /// The same under `regions`, each a box of the page.
    fn walked_under(
        document: &Document,
        regions: &[[f32; 4]],
        asked: impl Fn(&Walk<'_>) -> usize,
    ) -> Result<usize, String> {
        walked_by(document, regions, |walk, content| {
            walk.run_stream(content)?;
            Ok(asked(walk))
        })
    }

    /// What `walks` answers, given a walk of page 1 that is about to begin and the page's content.
    fn walked_by<T>(
        document: &Document,
        regions: &[[f32; 4]],
        walks: impl FnOnce(&mut Walk<'_>, &[u8]) -> Result<T, String>,
    ) -> Result<T, String> {
        let pages = Pages::new(document);
        let page = pages.get(0).expect("the fixture has a page");
        let content = page.content(document);
        let draw = crate::render::page_to_draw(&page, None, false);
        let interpretation = interpret_allowed(document, &draw, None);
        let base = base_transform(&page);
        let regions: Vec<[f32; 4]> = regions
            .iter()
            .map(|region| map_box(base, *region))
            .collect();
        let counts = HashMap::new();
        let mut walk = Walk::new(document, &page, &interpretation, regions.into(), &counts);
        walks(&mut walk, &content)
    }

    /// A page of `content` whose resources are `resources`, over the objects `more` from 5 on.
    fn drawn(content: &str, resources: &str, more: &[String]) -> Document {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
                 /Resources << {resources} >> >>"
            ),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        objects.extend(more.iter().cloned());
        assembled(&objects)
    }

    /// A Type 3 font whose one glyph `a` is `glyph`, and that states `/FontBBox` as all zero.
    fn type_3(glyph: &str) -> [String; 2] {
        [
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 0 0] /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 97 /LastChar 97 /Widths [1000] /CharProcs << /a 6 0 R >> \
             /Encoding << /Differences [97 /a] >> >>"
                .to_owned(),
            format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
        ]
    }

    /// `a` shown at each of `widths` line widths.
    fn at_widths(widths: usize) -> String {
        let mut content = String::from("BT /F1 .01 Tf 72 700 Td\n");
        for width in 0..widths {
            let _ = writeln!(content, "{width} w (a) Tj");
        }
        content.push_str("ET");
        content
    }

    /// Table 111's `d1` states the box, which no line width changes, so it is read once.
    #[test]
    fn a_glyph_that_states_its_box_is_read_once_at_every_width() {
        let document = drawn(
            &at_widths(9),
            "/Font << /F1 5 0 R >>",
            &type_3("1000 0 0 0 500 500 d1 0 0 500 500 re f"),
        );
        let runs = walked(&document, |walk| match &walk.codes {
            Some(super::Codes::Type3(marks)) => marks.known.lock().expect("no panic").readings,
            _ => 0,
        });
        assert_eq!(runs, Ok(1));
    }

    /// A long description measured at every width is work the walk's bound holds (ADR 10539).
    #[test]
    fn a_long_glyph_measured_at_many_widths_is_refused() {
        let glyph = format!("1000 0 d0 {} 0 0 500 500 re f", " ".repeat(1 << 20));
        let document = drawn(&at_widths(300), "/Font << /F1 5 0 R >>", &type_3(&glyph));
        let refused = walked(&document, |_| 0).expect_err("past the bound");
        assert!(refused.contains("redact/walked-content"), "{refused}");
    }

    /// A grey picture of `side` samples a side.
    fn picture(side: usize) -> String {
        let samples = side.saturating_mul(side);
        format!(
            "<< /Type /XObject /Subtype /Image /Width {side} /Height {side} /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Length {samples} >>\nstream\n{}\nendstream",
            "P".repeat(samples)
        )
    }

    /// Two hundred placements drawn alike are one cut, whatever stands between them (ADR 10539).
    #[test]
    fn an_image_drawn_alike_many_times_is_cut_once() {
        let content = "q 90 0 0 90 50 680 cm /Im Do Q\n".repeat(200);
        let document = drawn(&content, "/XObject << /Im 5 0 R >>", &[picture(8)]);
        assert_eq!(walked(&document, |walk| walk.clears.len()), Ok(1));
    }

    /// At different places the image is still read once, and each cut is charged: past the bound
    /// the page is refused before a sample is hashed.
    #[test]
    fn an_image_cut_in_many_places_is_read_once_and_refused_past_the_bound() {
        let places = |count: usize| {
            let mut content = String::new();
            for at in 0..count {
                let _ = writeln!(content, "q 40 0 0 30 60 690.{at:04} cm /Im Do Q");
            }
            content
        };
        let resources = "/XObject << /Im 5 0 R >>";
        let few = drawn(&places(50), resources, &[picture(8)]);
        assert_eq!(walked(&few, |walk| walk.image_readings), Ok(1));
        assert_eq!(walked(&few, |walk| walk.clears.len()), Ok(50));
        // Each place tests nearly 2^20 samples, 65 536 bytes' worth of the bound, which holds 4 096.
        let many = drawn(&places(9_000), resources, &[picture(1_024)]);
        let refused = walked(&many, |_| 0).expect_err("past the bound");
        assert!(refused.contains("redact/walked-content"), "{refused}");
    }

    /// Whether a picture shows no more than its own place is asked once, however often it is drawn and
    /// however large it is: its samples are past what a document keeps decoded.
    #[test]
    fn a_picture_drawn_many_times_is_decoded_once() {
        let decodes = |picture: String, count: usize| {
            let content = "q 90 0 0 90 50 680 cm /Im Do Q\n".repeat(count);
            let document = drawn(&content, "/XObject << /Im 5 0 R >>", &[picture]);
            let region = [[60.0, 690.0, 100.0, 720.0]];
            walked_by(&document, &region, |walk, content| {
                let asked = || {
                    let streams = document.decoded_streams();
                    streams.hits + streams.misses
                };
                let before = asked();
                walk.run_stream(content)?;
                Ok(asked() - before)
            })
            .expect("the page is walked")
        };
        for side in [100, 3_000] {
            let (one, fifty) = (decodes(picture(side), 1), decodes(picture(side), 50));
            assert_eq!(one, fifty, "{side}");
        }
    }

    /// A sample that is written as many is charged by what is written (ADR 10701): each of these takes
    /// one byte in the file and a mebibyte when it is cut, and the bound holds 4 096 of them.
    #[test]
    fn pictures_of_one_sample_that_ask_for_much_are_refused() {
        let of = |count: usize| {
            let mut content = String::new();
            let mut names = String::new();
            for at in 0..count {
                let _ = writeln!(content, "q 2048 0 0 2048 0 0 cm /I{at} Do Q");
                let _ = write!(names, "/I{at} {} 0 R ", at + 5);
            }
            let resources = format!("/XObject << {names} >>");
            drawn(&content, &resources, &vec![picture(1); count])
        };
        let one = walked(&of(1), |walk| {
            usize::try_from(walk.walked).unwrap_or(usize::MAX)
        });
        assert!(one.expect("the page is walked") > (1 << 20) / 16);
        let refused = walked(&of(4_200), |_| 0).expect_err("past the bound");
        assert!(refused.contains("redact/walked-content"), "{refused}");
        // The same picture written in the content.
        let inline = "q 2048 0 0 2048 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /G ID K EI Q\n";
        let document = drawn(inline, "", &[]);
        let one = walked(&document, |walk| {
            usize::try_from(walk.walked).unwrap_or(usize::MAX)
        });
        assert!(one.expect("the page is walked") > (1 << 20) / 16);
    }

    /// A written file in which a form under the region still leads to another file is refused
    /// (ADR 10678 decision 4), and so is one whose form keeps the data of its points.
    #[test]
    fn a_stand_in_found_when_the_file_is_read_back_is_refused() {
        for entry in [
            "/Ref << /F (plan.pdf) /Page 0 >>",
            "/PtData << /Names [/LAT] >>",
        ] {
            let form = format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] {entry} /Length 0 >>\n\
                 stream\n\nendstream"
            );
            let document = drawn("/X Do", "/XObject << /X 5 0 R >>", &[form]);
            let region = [[60.0, 690.0, 100.0, 720.0]];
            for is_read_back in [false, true] {
                let answer = walked_by(&document, &region, |walk, content| {
                    walk.reading_back = is_read_back;
                    walk.run_stream(content)
                });
                assert_eq!(answer.is_err(), is_read_back, "{entry}: {answer:?}");
            }
        }
    }

    /// A one-bit scan of `width` by `height` samples.
    fn scan(width: usize, height: usize) -> String {
        let length = width.div_ceil(8).saturating_mul(height);
        format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
             /BitsPerComponent 1 /ColorSpace /DeviceGray /Length {length} >>\nstream\n{}\nendstream",
            "P".repeat(length)
        )
    }

    /// `count` marks the size of a word, spread over a page 612 by 792 units.
    fn words(count: u8) -> Vec<[f32; 4]> {
        (0..count)
            .map(|at| {
                let left = 20.0 + 50.0 * f32::from(at % 11);
                let bottom = 20.0 + 25.0 * f32::from(at / 11);
                [left, bottom, left + 40.0, bottom + 12.0]
            })
            .collect()
    }

    /// **An honest scan is not refused** (ADR 10539): seventy points marked from corner to corner
    /// test their own samples, and not the picture's 64 Mi once for each mark.
    #[test]
    fn a_scan_marked_from_corner_to_corner_is_walked() {
        let document = drawn(
            "q 612 0 0 792 0 0 cm /Im Do Q",
            "/XObject << /Im 5 0 R >>",
            &[scan(8_192, 8_192)],
        );
        let points: Vec<[f32; 4]> = (0..70_u8)
            .map(|at| {
                let (x, y) = (f32::from(at) * 8.8, f32::from(at) * 11.4);
                [x, y, x + 1.0, y + 1.0]
            })
            .collect();
        assert_eq!(
            walked_under(&document, &points, |walk| walk.clears.len()),
            Ok(1)
        );
    }

    /// The limits ADR 10539 states: a 600 dpi scan of A4 and of A0 under three hundred marks the
    /// size of a word is walked, and the marks may cover the first a hundred times over and the
    /// second six.
    #[test]
    fn a_600_dpi_scan_under_hundreds_of_marks_is_inside_the_bound() {
        // §8.3.2.3's unit is 1/72 inch, so a sheet of `side` mm has `side` / 25.4 * 600 samples.
        let (a4, a0) = ((4_961, 7_016), (19_866, 28_087));
        let whole = [0.0, 0.0, 612.0, 792.0];
        let on_the_page = pdf_render::Transform::scale(612.0, 792.0);
        let cost = |(width, height): (usize, usize), regions: &[[f32; 4]]| {
            let layout = ImageLayout {
                width,
                height,
                components: 1,
                bits: 1,
            };
            clearing_work(layout, (on_the_page, regions)).div_ceil(SAMPLES_A_BYTE)
        };
        let words = words(240);
        for (sheet, covered) in [(a4, 100), (a0, 6)] {
            assert!(cost(sheet, &words) < MAX_WALKED / 8);
            let marks = vec![whole; covered];
            // What is left holds the reading of the samples, one bit or eight each.
            let read = u64::try_from(sheet.0 * sheet.1).expect("a small number");
            assert!(cost(sheet, &marks) + read.div_ceil(SAMPLES_A_BYTE) < MAX_WALKED);
        }
        assert!(cost(a4, &vec![whole; 124]) > MAX_WALKED);
        assert!(cost(a0, &[whole; 8]) > MAX_WALKED);

        let document = drawn(
            "q 612 0 0 792 0 0 cm /Im Do Q",
            "/XObject << /Im 5 0 R >>",
            &[scan(a4.0, a4.1)],
        );
        assert_eq!(
            walked_under(&document, &words, |walk| walk.clears.len()),
            Ok(1)
        );
    }

    /// An inline picture's samples are read and tested like any other's, and held to the same bound
    /// (ADR 10539).
    #[test]
    fn an_inline_picture_is_charged_like_any_other() {
        let side = 2_048;
        let samples = vec![0; side * side];
        let packed = super::flate_encode(&samples, 9).expect("zeros");
        let hex = packed
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .concat();
        let one = format!(
            "q 90 0 0 90 50 680 cm BI /W {side} /H {side} /BPC 8 /CS /G /F [/AHx /Fl] ID {hex}> EI Q\n"
        );
        let document = drawn(&one, "", &[]);
        // Read once and tested under one mark: more than its 4 Mi samples, 16 to the byte.
        let read = u64::try_from(samples.len()).expect("small") / SAMPLES_A_BYTE;
        assert_eq!(
            walked(&document, |walk| usize::from(walk.walked > read)),
            Ok(1)
        );
        let marks = vec![[50.0, 680.0, 140.0, 770.0]; 1_100];
        let refused = walked_under(&document, &marks, |_| 0).expect_err("past the bound");
        assert!(refused.contains("redact/walked-content"), "{refused}");
    }

    /// A glyph whose box its font withdraws is run to be measured, once however often it is shown
    /// at one line width, and again at another (review 2500's W15, ADR 10454).
    #[test]
    fn a_type_3_glyph_is_measured_once_however_often_it_is_shown() {
        let shown = "a".repeat(1_000);
        let content = format!("BT /F1 .01 Tf 72 700 Td ({shown}) Tj ({shown}) Tj 9 w (aa) Tj ET");
        let glyph = "1000 0 d0 0 0 500 500 re f";
        let document = assembled(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 0 0] /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 97 /LastChar 97 /Widths [1000] /CharProcs << /a 6 0 R >> \
             /Encoding << /Differences [97 /a] >> >>"
                .to_owned(),
            format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
        ]);
        let runs = walked(&document, |walk| match &walk.codes {
            Some(super::Codes::Type3(marks)) => marks.known.lock().expect("no panic").readings,
            _ => 0,
        });
        assert_eq!(runs, Ok(2));
    }

    #[test]
    fn a_font_named_by_reference_is_read_once_however_often_it_is_selected() {
        let document = file(
            "5 0 R",
            &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"],
        );
        assert_eq!(readings(&document), 1);
    }

    #[test]
    fn a_composite_font_with_an_embedded_cmap_is_read_once() {
        let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
                    /CMapName /Planted def /CMapType 1 def 1 begincodespacerange <00> <FF> \
                    endcodespacerange 1 begincidrange <00> <FF> 0 endcidrange endcmap \
                    CMapName currentdict /CMap defineresource pop end end";
        let cmap_stream = format!(
            "<< /Type /CMap /CMapName /Planted /CIDSystemInfo << /Registry (Adobe) /Ordering \
             (Identity) /Supplement 0 >> /Length {} >>\nstream\n{cmap}\nendstream",
            cmap.len()
        );
        let document = file(
            "5 0 R",
            &[
                "<< /Type /Font /Subtype /Type0 /BaseFont /Planted /Encoding 6 0 R \
                 /DescendantFonts [7 0 R] >>",
                &cmap_stream,
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Planted /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /DW 500 >>",
            ],
        );
        assert_eq!(readings(&document), 1);
    }

    #[test]
    fn a_font_written_in_the_resource_dictionary_is_read_once_in_its_scope() {
        let document = file(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            &[],
        );
        assert_eq!(readings(&document), 1);
    }
}
