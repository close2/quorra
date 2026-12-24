//! Reading mesh shadings (PDF types 4, 5, 6 and 7) into triangles.
//!
//! All four describe the same thing — an area of smoothly varying colour — and differ only
//! in how the file writes it down. Types 4 and 5 give triangles directly, as a strip with
//! edge flags or as a lattice of rows. Types 6 and 7 give Bézier *patches*: a Coons patch
//! is bounded by four cubic curves, and a tensor-product patch adds four interior control
//! points. A Coons patch is exactly a tensor patch whose interior points are implied by its
//! boundary, so both are converted to the tensor form and evaluated once.
//!
//! A triangle mesh leaves here as triangles, carrying a colour at each corner, or, where the
//! shading states a `/Function`, the parametric value at each corner beside the sampled
//! function. A patch mesh leaves as patches — [`pdf_render::SurfacePatch`], the control net and
//! what its corners carry — because how finely a patch's silhouette must be drawn is a question
//! in device pixels that only the device can answer (ADR 1217); a patch whose colours this crate
//! has to convert between its corners carries them at a lattice of its unit square (ADR 2546).
//!
//! # Where the interpolation happens is a `shall` about a space
//!
//! §8.7.4.4 makes the shading's `/ColorSpace` the space "in which colour interpolation is
//! performed", and gives each family a rule. A device space may be converted "at any time
//! (before or after any interpolation on the colour values in the shading)", so a vertex in one
//! is converted as it is read and the rasteriser's linear interpolation between device colours is
//! the clause's own answer. A CIE-based, `Separation` or `DeviceN` space is not: "all gradient
//! fill calculations shall be performed in that space", and conversion "shall occur only after
//! all interpolation calculations have been performed". A display list carries device colours,
//! so a vertex in one of those spaces keeps its `Components` here and its triangle is
//! subdivided until linear interpolation between the converted corners stays within §10.7.3's
//! tolerance of the conversion of the interpolated components — which is that clause's own
//! licence, "PDF processors may actually compute colour values only for some subset of the
//! points in the target area", taken at the tolerance it names. `Corner::emit` is the seam.
//!
//! # Which of the two a mesh carries is a `shall` about an order
//!
//! §8.7.4.5.5: "\[a]ll linear interpolation within the triangle mesh shall be done using the t
//! values. After interpolation, the results shall be passed to the function(s) specified in
//! the Function entry to determine the colour at each point." Evaluating the function at each
//! vertex and interpolating the colours it returns is the same picture only where the function
//! is a straight line, and nothing about the result says which was done — so the parameter is
//! what leaves here, and [`pdf_render::Corners`] is where the distinction is kept.
//!
//! # The data is a bit stream, not a byte stream
//!
//! Coordinates, colour components and edge flags each occupy a width the dictionary
//! chooses, and they are packed without regard for byte boundaries — except that each
//! *vertex* in a triangle mesh is padded to a whole number of bytes, and each patch is not.
//! Getting that padding wrong shifts every subsequent value by a few bits, which produces a
//! mesh that is plausible and wrong rather than one that fails.

use pdf_render::{Color, Corners, PatchCorners, PatchMesh, Point, Ramp, SurfacePatch, Triangle};
use pdf_syntax::{Dictionary, Document, Stream};

use crate::colour::ColourSpace;
use crate::function::{BitReader, Function};
use crate::shading::Colouring;

/// How many times one triangle may be halved along each edge before §8.7.4.4's subdivision
/// stops and the triangle is emitted as it stands.
///
/// Each level quarters the interpolation error of a smooth conversion and multiplies the
/// triangles by four. A tint transform curving over its whole range — `t²`, the fixture in
/// `tests/shadings.rs` — starts a quarter of the component range out and is inside §10.7.3's
/// default tolerance of 1/256 after three levels, so six leaves the same margin again. A
/// triangle still outside the tolerance at this depth has a conversion that is not smooth at
/// the scale of the triangle, which is §10.7.3's NOTE 1 — a sampled function "sampled at too low
/// a frequency, in which case the accuracy defined by the smoothness tolerance cannot be
/// guaranteed" — and it is emitted and said, not pursued: [`Mesh::coarse`].
const MAX_REFINEMENT_DEPTH: usize = 6;

/// How many colour conversions one patch mesh's lattices may cost, past the nine every patch is
/// asked with — [`MeshReader::patch_colours`].
///
/// A patch whose conversion bends is converted at a lattice of its unit square, refined by
/// doubling along the axis that still bends until every cell is linear to §10.7.3's tolerance or
/// a cell count reaches [`pdf_render::MAX_PATCH_GRID_CELLS`]. Each level's conversions are charged
/// here *before* they are made, so a mesh of [`MAX_PATCHES`] patches each bending past every
/// lattice spends this many conversions and holds at most this many colours — four mebibytes —
/// and every patch after the bound travels with its four converted corners, the mesh reported as
/// [`Mesh::coarse`]. The same figure as [`MAX_TRIANGLES`], which is what the triangles this
/// replaced were allowed to cost: a mesh tessellated here spent two hundred triangles and 121
/// conversions on every patch, and the bound stopped it after some thirteen hundred patches. The
/// first question, nine conversions a patch, is not charged: it is the cost of reading a patch at
/// all, which [`MAX_PATCHES`] bounds, and a patch it answers travels as four colours as before.
/// §10.7.3 licenses the bound — "\[e]ach output device may have internal limits". ADR 2546.
const LATTICE_CONVERSIONS: usize = MAX_TRIANGLES;

/// How many triangles a mesh may hold before §8.7.4.4's subdivision stops adding to it.
///
/// Half of [`MAX_TRIANGLES`], so that the document's own triangles always fit ahead of the ones
/// this crate adds to draw them accurately: a subdivision that ran a mesh into that bound would
/// have the document's later patches dropped and reported as `max_mesh_triangles`, which is the
/// wrong sentence for what happened. Past this the remaining triangles are emitted as the file
/// states them and [`Mesh::coarse`] says so. A subdivision already under way finishes, so the
/// count may pass this by fewer than `4^MAX_REFINEMENT_DEPTH` triangles, which is under the
/// other half.
const REFINED_TRIANGLES: usize = MAX_TRIANGLES / 2;

/// Most triangles one shading may produce.
///
/// A mesh stream is compressed, so a few kilobytes can describe an unbounded number of
/// patches. This is the decompression-bomb bound for shadings, and ISO 32000-2 §10.7.3 is
/// where a bound of this kind is licensed — "\[e]ach output device may have internal limits" —
/// the same sentence [`crate::shading`]'s `MAX_FUNCTION_CELLS` rests on.
///
/// **It is counted in this program's triangles**, which is why it is public: a free-form or
/// lattice mesh's triangles are the document's own, with the ones §8.7.4.4's subdivision adds. A
/// patch mesh travels to the backend as patches (ADRs 1217, 2546), so how many patches a
/// document may state is [`MAX_PATCHES`]'s. `examples/mesh_triangle_census` keeps the relation measured
/// rather than assumed: over `doc/pdf.js/test/pdfs`, the four `doc/corpora/` submodules and
/// `corpus-cache/openpreserve` — 1516 files, 40 mesh paints — the largest is 23.3% of this bound
/// and no page reports it.
pub const MAX_TRIANGLES: usize = 1 << 18;

/// Most patches one type 6 or type 7 shading may state.
///
/// A bound of its own rather than [`MAX_TRIANGLES`] divided by a tessellation's fineness, because
/// a document's patch budget is a property of the document and of this program's memory, and a
/// fineness is a property of neither — a patch that travels is subdivided by the backend under
/// the device transform, after this bound has been applied. Sixteen thousand
/// patches is some three megabytes of control nets and corner colours, and fifty times the
/// largest mesh any corpus on this disk paints with (`examples/mesh_triangle_census`). §10.7.3
/// licenses it, as it licenses [`MAX_TRIANGLES`] — "\[e]ach output device may have internal
/// limits". ADR 1217.
pub const MAX_PATCHES: usize = 1 << 14;

/// A mesh stream that is not the whole number of triangles, rows or patches its clause asks for,
/// by what was met where the reading stopped.
///
/// ISO 32000-2 §8.7.4.5.5 states the consequence for a free-form mesh:
///
/// > The stream shall provide vertex data for a whole number of triangles with appropriate edge
/// > flags; otherwise, an error occurs.
///
/// The reading keeps what precedes the fault — every triangle or patch before it is whole and
/// placed where its producer put it — and draws none of what follows, since nothing after a
/// misread flag or a missing value can be placed. That is a page drawing less than the document
/// states, so the fault travels to the interpreter beside the mesh and is reported there, as
/// [`MAX_TRIANGLES`]'s cut is: a mesh whose second half is lost would otherwise read as a finished
/// picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeshFault {
    /// A type 4 edge flag of 3. Table 81: "\[t]he value for the edge flag shall be 0, 1, or 2",
    /// read from "only the least significant 2 bits in each flag value".
    EdgeFlagNotAdmitted,
    /// An edge flag that continues the previous triangle (1 or 2, type 4) or the previous patch
    /// (1, 2 or 3, types 6 and 7) where there is none: §8.7.4.5.5's continuation is "a single new
    /// vertex combined with two vertices of the preceding triangle", and §8.7.4.5.7's takes an
    /// edge "of the previous patch".
    ContinuationWithNothingToContinue {
        /// The flag's value, its least significant two bits.
        flag: u32,
    },
    /// A type 4 stream that ends inside a triangle: a flag of 0 is to be followed by at least two
    /// more vertices (§8.7.4.5.5), or the stream holds data for a vertex it does not finish.
    PartTriangle,
    /// A type 5 stream that ends inside a row of the lattice: Table 82's `/VerticesPerRow` is
    /// "\[t]he number of vertices in each row of the lattice", and the last row holds fewer.
    PartRow,
    /// A type 6 or 7 stream that ends inside a patch: Table 84 names the data values each edge
    /// flag is followed by, and the stream stops before the last of them.
    PartPatch,
}

impl std::fmt::Display for MeshFault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EdgeFlagNotAdmitted => formatter.write_str(
                "a type 4 vertex carries edge flag 3, which Table 81 does not admit (§8.7.4.5.5)",
            ),
            Self::ContinuationWithNothingToContinue { flag } => write!(
                formatter,
                "edge flag {flag} continues a triangle or patch the stream has not given                  (§8.7.4.5.5, §8.7.4.5.7)"
            ),
            Self::PartTriangle => formatter.write_str(
                "the stream ends inside a triangle, where §8.7.4.5.5 asks for a whole number of                  them",
            ),
            Self::PartRow => formatter.write_str(
                "the stream ends inside a row of fewer vertices than /VerticesPerRow (§8.7.4.5.6)",
            ),
            Self::PartPatch => formatter.write_str(
                "the stream ends inside a patch, before the data values Table 84 names                  (§8.7.4.5.7)",
            ),
        }
    }
}

/// Why one of the readers below stopped where it did.
///
/// One answer rather than a flag per cause, because a reading stops once: at the stream's end, at
/// a bound of this program's, or at a fault of the stream's own.
enum Stop {
    /// The stream was read to its end.
    End,
    /// The bound of that name stopped the reading with more of the stream to come.
    Bound(&'static str),
    /// The stream is malformed here.
    Fault(MeshFault),
}

/// Reads a mesh shading's stream into triangles, with the ramp a parametric mesh needs.
///
/// [`Mesh::truncated`] names the bound that stopped the reading with more of the stream to come,
/// and [`Mesh::malformed`] the fault of the stream's own that stopped it, so the caller can say
/// that the page is drawing less than the document states.
///
/// The ramp is `Some` exactly where the shading states a `/Function`, which is exactly where
/// the triangles carry [`Corners::Parameters`]: §8.7.4.5.5 interpolates the parameter and
/// calls the function afterwards, so the function crosses into the display list as the
/// samples of itself that [`Ramp`] already is for an axial or a radial shading.
///
/// Returns `None` when the stream is unreadable or describes no triangles, which the
/// caller reports rather than drawing an empty shading. A stream whose fault comes before its
/// first whole triangle or patch is returned empty with [`Mesh::malformed`] set, so the caller's
/// report can name the fault.
pub(crate) fn read(
    document: &Document,
    stream: &Stream,
    kind: i64,
    space: &ColourSpace,
    functions: &[Function],
    colouring: Colouring<'_>,
) -> Option<Mesh> {
    let dict = &stream.dict;
    let data = document.decoded_stream_data(stream)?;

    let coordinate_bits = bits(
        document,
        dict,
        "BitsPerCoordinate",
        &[1, 2, 4, 8, 12, 16, 24, 32],
    )?;
    let component_bits = bits(document, dict, "BitsPerComponent", &[1, 2, 4, 8, 12, 16])?;
    // Type 5 is a lattice and carries no flags; the others need one per vertex or patch.
    let flag_bits = if kind == 5 {
        0
    } else {
        bits(document, dict, "BitsPerFlag", &[2, 4, 8])?
    };

    // When a shading has functions, the stream carries a single parameter per vertex
    // rather than a full colour, and the functions turn it into one.
    let components = if functions.is_empty() {
        space.components()
    } else {
        1
    };

    let decode = decode_ranges(document, dict)?;
    if decode.len() < components.checked_add(2)? {
        return None;
    }

    // §8.7.4.4's rule for the family, answered once: `Some` is the space the gradient is
    // calculated in, and `None` is a device space converted as it is read.
    let interpolation = space.interpolates_in();
    let reader = MeshReader {
        decode,
        components,
        coordinate_bits,
        component_bits,
        flag_bits,
        space,
        interpolation: interpolation.unwrap_or(space),
        functions,
        colouring,
    };

    // Type 5's lattice width is read before the vertices, whichever of the two things a
    // vertex carries.
    let per_row = if kind == 5 {
        let per_row =
            usize::try_from(document.integer_key(dict, "VerticesPerRow").unwrap_or(0)).ok()?;
        if per_row < 2 {
            return None;
        }
        per_row
    } else {
        0
    };

    let mut bits = BitReader::new(&data);
    let mut refinement = Refinement::default();
    // The three readings differ only in what a vertex carries, which is what the two clauses
    // make the whole question: the one parametric value the function takes (§8.7.4.5.5), the
    // components of a space the gradient shall be calculated in (§8.7.4.4), or a device colour.
    let ((triangles, patches, stop), ramp) = if !functions.is_empty() {
        (
            reader.triangles::<f32>(&mut bits, kind, per_row, &mut refinement)?,
            Some(reader.ramp()),
        )
    } else if interpolation.is_some() {
        (
            reader.triangles::<Components>(&mut bits, kind, per_row, &mut refinement)?,
            None,
        )
    } else {
        (
            reader.triangles::<Color>(&mut bits, kind, per_row, &mut refinement)?,
            None,
        )
    };

    let (truncated, malformed) = match stop {
        Stop::End => (None, None),
        Stop::Bound(bound) => (Some(bound), None),
        Stop::Fault(fault) => (None, Some(fault)),
    };
    (!triangles.is_empty() || patches.is_some() || malformed.is_some()).then_some(Mesh {
        triangles,
        patches,
        ramp,
        truncated,
        malformed,
        coarse: refinement.coarse,
    })
}

/// What reading a mesh stream produced, and what a bound cost it.
///
/// A struct rather than a pair, because the third member is the one a caller must not be able to
/// ignore by accident: [`MAX_TRIANGLES`] stops a mesh part-way, and a page that drew the part
/// without saying so is exactly the silent drop `pdf_model::content` forbids. Every bound in this
/// crate is reported as `pdf_model::Unsupported::LimitReached`, this one included.
pub(crate) struct Mesh {
    /// The triangles of a type 4 or type 5 mesh, in the order they are to be painted.
    ///
    /// Empty exactly where [`Mesh::patches`] is `Some`.
    pub(crate) triangles: Vec<Triangle>,
    /// Types 6 and 7, where the fineness of the tessellation is the device's to choose.
    ///
    /// `None` for the triangle meshes, which have no surface to approximate.
    /// `pdf_render::SurfacePatch` has why a patch travels, and `pdf_render::PatchCorners::Grid`
    /// how one whose colours §8.7.4.4 requires be converted after the interpolation does.
    pub(crate) patches: Option<PatchMesh>,
    /// The ramp a parametric mesh needs, `Some` exactly where the shading states a `/Function`.
    pub(crate) ramp: Option<Ramp>,
    /// The bound that stopped the reading with a vertex, a row or a patch still to come, by
    /// name: [`MAX_TRIANGLES`] on a triangle mesh and [`MAX_PATCHES`] on a patch mesh, and
    /// `None` where the whole stream was read.
    ///
    /// The *name* rather than a flag, because the two bounds are now different numbers counting
    /// different things and a report naming the one that did not fire is a report about nothing
    /// (ADR 1217).
    pub(crate) truncated: Option<&'static str>,
    /// The fault of the stream's own that stopped the reading, and `None` where the stream was
    /// read to its end or to a bound; see [`MeshFault`].
    pub(crate) malformed: Option<MeshFault>,
    /// [`MAX_REFINEMENT_DEPTH`] or [`REFINED_TRIANGLES`] stopped §8.7.4.4's subdivision with a
    /// triangle still outside §10.7.3's tolerance, or a patch's lattice outgrew its share of
    /// `pdf_render::MAX_PATCH_TRIANGLES` (`pdf_render::PatchMesh::outgrows_its_share`), so
    /// somewhere in this mesh a rasteriser's linear interpolation between device colours stands in
    /// for the clause's interpolation in the shading's own space by more than the tolerance allows.
    pub(crate) coarse: bool,
}

/// What §8.7.4.4's subdivision has to say for itself once a mesh has been read.
#[derive(Debug, Default)]
struct Refinement {
    /// A bound stopped a subdivision short of the tolerance; see [`Mesh::coarse`].
    coarse: bool,
    /// Conversions [`MeshReader::patch_colours`] has spent on this mesh past each patch's first
    /// question, against [`LATTICE_CONVERSIONS`].
    lattice_conversions: usize,
}

impl Refinement {
    /// Charges `conversions` to [`LATTICE_CONVERSIONS`] before they are made, or says the bound
    /// stops them and marks the mesh [`Mesh::coarse`].
    fn charge_lattice(&mut self, conversions: usize) -> bool {
        let after = self.lattice_conversions.saturating_add(conversions);
        if after > LATTICE_CONVERSIONS {
            self.coarse = true;
            return false;
        }
        self.lattice_conversions = after;
        true
    }
}

/// Reads a bit width, checking it against the values the specification permits.
fn bits(document: &Document, dict: &Dictionary, key: &str, allowed: &[i64]) -> Option<u32> {
    let value = document.integer_key(dict, key)?;
    allowed
        .contains(&value)
        .then(|| u32::try_from(value).ok())?
}

/// Reads `/Decode` as low/high pairs.
fn decode_ranges(document: &Document, dict: &Dictionary) -> Option<Vec<(f32, f32)>> {
    let array = document.get_key(dict, "Decode");
    let items = array.as_array()?;
    let values: Vec<f32> = items
        .iter()
        // Each value's meaning is its place, so nothing is read past one that is no number.
        .map_while(|item| document.resolve(item).as_number())
        .map(|value| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a decode bound outside f32's range is not a bound"
            )]
            {
                value as f32
            }
        })
        .collect();
    if values.is_empty() || !values.len().is_multiple_of(2) {
        return None;
    }
    Some(
        values
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|pair| Some((*pair.first()?, *pair.get(1)?)))
            .collect(),
    )
}

/// One vertex: where it is and what it carries — a colour, or §8.7.4.5.5's parameter.
#[derive(Debug, Clone)]
struct Vertex<C> {
    point: Point,
    corner: C,
}

impl<C: Corner> Vertex<C> {
    /// The vertex halfway to `other`, in position and in what it carries.
    ///
    /// Straight in both: the geometry inside a mesh triangle is linear by §8.7.4.5.5, and the
    /// carried quantity is linear in the space this reader interpolates it in.
    fn midpoint(&self, other: &Self) -> Self {
        Self {
            point: Point::new(
                f32::midpoint(self.point.x, other.point.x),
                f32::midpoint(self.point.y, other.point.y),
            ),
            corner: self.corner.mix(&other.corner, 0.5),
        }
    }
}

/// What a vertex carries, and the three things the reader does with it.
///
/// A mesh states either a colour per vertex or one parametric value per vertex, and the
/// clause makes that a choice about *what is interpolated* rather than about a format — and
/// §8.7.4.4 then makes a colour's own space a third answer to the same question. The reading
/// of the stream is identical in all three cases — the flags, the lattice, the patches and
/// their shared edges — so the difference between them lives here and nowhere else.
trait Corner: Clone {
    /// Reads one vertex's worth of the stream.
    fn read(reader: &MeshReader<'_>, bits: &mut BitReader<'_>) -> Option<Self>;

    /// The value `t` of the way from `self` to `other`, which a patch's interior needs.
    fn mix(&self, other: &Self, t: f32) -> Self;

    /// A value for a patch slot the stream is about to fill, so that a patch's four corners
    /// can be an array before all four have been read.
    fn placeholder() -> Self;

    /// Appends the triangles a rasteriser draws for this one.
    ///
    /// One triangle wherever a rasteriser's linear interpolation between its corners *is* the
    /// clause's answer — device colours, or §8.7.4.5.5's parameter — and, for [`Components`],
    /// as many as §8.7.4.4 needs. `refinement` is where the last of those says a bound stopped
    /// it. Every triangle goes through here so that the bound the callers count,
    /// [`MAX_TRIANGLES`], counts what was actually emitted.
    fn emit(
        reader: &MeshReader<'_>,
        vertices: [Vertex<Self>; 3],
        out: &mut Vec<Triangle>,
        refinement: &mut Refinement,
    );

    /// This patch's colour as a device can carry it.
    ///
    /// §8.7.4.5.7 makes a patch's interior a bilinear mix of its four corners, so a device
    /// given the four draws the clause's own answer — *provided* the quantity mixed is one the
    /// device holds. A colour and §8.7.4.5.5's parameter both are. [`Components`] are not: the
    /// mix §8.7.4.4 asks for is in a colour space, and converting a space is what no backend
    /// does (ADR 0028), so that impl converts the mix here, at as many points of the unit square
    /// as §10.7.3's tolerance needs — four where the conversion is linear across the patch, a
    /// lattice where it is not — and the device draws the silhouette at its own fineness either
    /// way (ADRs 1217, 2546). `refinement` is where a bound on that lattice says it stopped.
    fn deferred(
        reader: &MeshReader<'_>,
        corners: &[Self; 4],
        refinement: &mut Refinement,
    ) -> PatchCorners;
}

impl Corner for Color {
    fn read(reader: &MeshReader<'_>, bits: &mut BitReader<'_>) -> Option<Self> {
        let mut values = Vec::with_capacity(reader.components);
        for index in 0..reader.components {
            let raw = bits.read(reader.component_bits)?;
            values.push(reader.decode_at(index.checked_add(2)?, raw, reader.component_bits));
        }
        Some(reader.colouring.into.paint(reader.space, &values))
    }

    fn mix(&self, other: &Self, t: f32) -> Self {
        mix_colour(*self, *other, t)
    }

    fn placeholder() -> Self {
        Color::BLACK
    }

    fn emit(
        _: &MeshReader<'_>,
        vertices: [Vertex<Self>; 3],
        out: &mut Vec<Triangle>,
        _: &mut Refinement,
    ) {
        let [a, b, c] = vertices;
        out.push(Triangle {
            points: [a.point, b.point, c.point],
            corners: Corners::Colours([a.corner, b.corner, c.corner]),
        });
    }

    fn deferred(_: &MeshReader<'_>, corners: &[Self; 4], _: &mut Refinement) -> PatchCorners {
        // A patch carried whole is mixed by the *device*, so the four colours a device mixes
        // are the four the file states.
        PatchCorners::Colours(*corners)
    }
}

/// The colour `t` of the way from `from` to `to`, channel by channel — what a rasteriser does
/// between two corners it is handed, written once so the tolerance below measures the same
/// arithmetic.
fn mix_colour(from: Color, to: Color, t: f32) -> Color {
    Color {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

/// A vertex's colour as the components the file states, in the space ISO 32000-2 §8.7.4.4 has
/// the gradient calculated in.
///
/// > If ColorSpace is a CIE-based colour space, all gradient fill calculations shall be
/// > performed in that space. Conversion to device colours shall occur only after all
/// > interpolation calculations have been performed.
///
/// and, of a `Separation` or `DeviceN` space,
///
/// > In that case, gradient fill calculations shall be performed in the designated Separation
/// > or DeviceN colour space before conversion to the alternate space. Thus, nonlinear tint
/// > transformation functions shall be accommodated for an optimal representation of the
/// > shading.
///
/// An `Indexed` space's values "shall be immediately converted to the base colour space", which
/// [`ColourSpace::entry_of`] is, and the base's rule then applies.
///
/// A display list carries device colours, so what leaves here is still a triangle with a colour
/// at each corner — but as many triangles as it takes for linear interpolation between those
/// corners to stay within §10.7.3's tolerance of the conversion of the interpolated components.
/// [`MeshReader::refine`] is the subdivision.
#[derive(Debug, Clone)]
struct Components(Vec<f32>);

impl Corner for Components {
    fn read(reader: &MeshReader<'_>, bits: &mut BitReader<'_>) -> Option<Self> {
        let mut values = Vec::with_capacity(reader.components);
        for index in 0..reader.components {
            let raw = bits.read(reader.component_bits)?;
            values.push(reader.decode_at(index.checked_add(2)?, raw, reader.component_bits));
        }
        Some(Self(reader.space.entry_of(&values)))
    }

    fn mix(&self, other: &Self, t: f32) -> Self {
        Self(
            self.0
                .iter()
                .zip(other.0.iter())
                .map(|(from, to)| from + (to - from) * t)
                .collect(),
        )
    }

    fn placeholder() -> Self {
        Self(Vec::new())
    }

    fn emit(
        reader: &MeshReader<'_>,
        vertices: [Vertex<Self>; 3],
        out: &mut Vec<Triangle>,
        refinement: &mut Refinement,
    ) {
        let colours = vertices
            .each_ref()
            .map(|vertex| reader.colour_of(&vertex.corner));
        reader.refine(vertices, colours, 0, out, refinement);
    }

    /// The patch's colour converted at the corners, or at a lattice of the unit square where
    /// the conversion is not linear across the patch to §10.7.3's tolerance:
    /// [`MeshReader::patch_colours`].
    fn deferred(
        reader: &MeshReader<'_>,
        corners: &[Self; 4],
        refinement: &mut Refinement,
    ) -> PatchCorners {
        reader.patch_colours(corners, refinement)
    }
}

impl Corner for f32 {
    fn read(reader: &MeshReader<'_>, bits: &mut BitReader<'_>) -> Option<Self> {
        let raw = bits.read(reader.component_bits)?;
        Some(reader.fraction_of_range(reader.decode_at(2, raw, reader.component_bits)))
    }

    fn mix(&self, other: &Self, t: f32) -> Self {
        self + (other - self) * t
    }

    fn placeholder() -> Self {
        0.0
    }

    fn emit(
        _: &MeshReader<'_>,
        vertices: [Vertex<Self>; 3],
        out: &mut Vec<Triangle>,
        _: &mut Refinement,
    ) {
        let [a, b, c] = vertices;
        out.push(Triangle {
            points: [a.point, b.point, c.point],
            corners: Corners::Parameters([a.corner, b.corner, c.corner]),
        });
    }

    fn deferred(_: &MeshReader<'_>, corners: &[Self; 4], _: &mut Refinement) -> PatchCorners {
        // §8.7.4.5.7: "[a]ll linear interpolation within the mesh shall be done using the t
        // values. After interpolation, the results shall be passed to the function(s) specified
        // in the Function entry" — so the parameter is what travels, and the ramp beside it is
        // what the device reads afterwards (ADR 0292).
        PatchCorners::Parameters(*corners)
    }
}

/// The parsed shape of a mesh stream, ready to read vertices from.
struct MeshReader<'a> {
    decode: Vec<(f32, f32)>,
    components: usize,
    coordinate_bits: u32,
    component_bits: u32,
    flag_bits: u32,
    space: &'a ColourSpace,
    /// The space §8.7.4.4 has the gradient calculated in — `space` itself, or an `Indexed`
    /// space's base — and the one a [`Components`] vertex is converted from. Read by nothing on
    /// the other two routes.
    interpolation: &'a ColourSpace,
    functions: &'a [Function],
    /// §10.7.3's resolution and §8.6.5.9's conversion, which every colour a mesh produces needs.
    colouring: Colouring<'a>,
}

impl MeshReader<'_> {
    /// Reads the whole stream as one of the four mesh types, whichever thing a vertex carries.
    ///
    /// `per_row` is type 5's `/VerticesPerRow` and is read by nothing else.
    fn triangles<C: Corner>(
        &self,
        bits: &mut BitReader<'_>,
        kind: i64,
        per_row: usize,
        refinement: &mut Refinement,
    ) -> Option<(Vec<Triangle>, Option<PatchMesh>, Stop)> {
        match kind {
            4 => {
                let (triangles, stop) = self.free_form::<C>(bits, refinement);
                Some((triangles, None, stop))
            }
            5 => {
                let (triangles, stop) = self.lattice::<C>(bits, per_row, refinement);
                Some((triangles, None, stop))
            }
            6 | 7 => Some(self.patches::<C>(bits, kind == 7, refinement)),
            _ => None,
        }
    }

    /// §10.7.3's tolerance, as the fraction of a component's range it is stated in.
    ///
    /// [`Colouring::resolution`] is the sample count `Ramp::resolution_for` derived from the
    /// same tolerance — at least `1/t` samples for a tolerance of `t` — so the reciprocal is
    /// the tolerance as this device honours it, and a mesh and a ramp under one graphics state
    /// answer to one number.
    fn tolerance(&self) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a sample count between 256 and 4096, exact in an f32"
        )]
        let resolution = self.colouring.resolution as f32;
        1.0 / resolution
    }

    /// The device colour a set of components in [`Self::interpolation`] becomes: §8.6.5.9's
    /// conversion.
    fn colour_of(&self, components: &Components) -> Color {
        self.colouring.into.paint(self.interpolation, &components.0)
    }

    /// A patch's colour, converted at its four corners where the conversion is linear across it to
    /// §10.7.3's tolerance and at a lattice of its unit square where it is not.
    ///
    /// §8.7.4.4 requires the bilinear interpolation §8.7.4.5.7 fills a patch by be performed in
    /// the shading's space and converted afterwards; a device mixes converted colours, and the
    /// two agree only where the conversion is linear. So the question is asked of each cell of a
    /// lattice, starting from the whole patch as one cell: at the cell's four edge midpoints and
    /// its centre, is the conversion of the interpolated components within the tolerance of the
    /// bilinear mix of the cell's four converted corners? A midpoint of an edge along `u` that
    /// fails says the conversion bends along `u`, one along `v` says `v`, and the centre alone
    /// says both; each axis that bends somewhere has its cell count doubled, and the lattice is
    /// converted again. The answer is the first lattice every cell of which clears the question —
    /// four corners, for every patch whose conversion is linear across it, which is what
    /// ADR 1058's nine-point question already answered and costs what it cost. What five points
    /// cannot see is a conversion that turns between them and back, which §10.7.3's NOTE 1
    /// concedes of a sampled function.
    ///
    /// **Bounded before the work.** A cell count stops at [`pdf_render::MAX_PATCH_GRID_CELLS`],
    /// and every level's conversions are charged to [`LATTICE_CONVERSIONS`] before they are
    /// made; either bound stopping the search leaves the lattice it has, and the mesh is
    /// [`Mesh::coarse`] — drawn, and said to be coarser than the tolerance asked.
    fn patch_colours(
        &self,
        corners: &[Components; 4],
        refinement: &mut Refinement,
    ) -> PatchCorners {
        let tolerance = self.tolerance();
        let converted = corners.each_ref().map(|corner| self.colour_of(corner));
        let mut cells = (1_u32, 1_u32);
        // `u`-major, as `pdf_render::PatchGrid` holds it: (0,0), (0,1), (1,0), (1,1).
        let mut colours = vec![converted[0], converted[1], converted[3], converted[2]];
        let mut first = true;
        loop {
            let test_cost = 5_usize
                .saturating_mul(cells.0 as usize)
                .saturating_mul(cells.1 as usize);
            if !first && !refinement.charge_lattice(test_cost) {
                break;
            }
            first = false;
            let (along_u, along_v) = self.bends(corners, cells, &colours, tolerance);
            if !along_u && !along_v {
                break;
            }
            let double = |count: u32, bends: bool| count.saturating_mul(if bends { 2 } else { 1 });
            let next = (double(cells.0, along_u), double(cells.1, along_v));
            if next.0.max(next.1) > pdf_render::MAX_PATCH_GRID_CELLS {
                refinement.coarse = true;
                break;
            }
            let build_cost = (next.0 as usize)
                .saturating_add(1)
                .saturating_mul((next.1 as usize).saturating_add(1));
            if !refinement.charge_lattice(build_cost) {
                break;
            }
            cells = next;
            colours = self.lattice_colours(corners, cells);
        }
        if cells == (1, 1) {
            return PatchCorners::Colours(converted);
        }
        // `None` is unreachable as built — both counts are inside the bound and
        // `lattice_colours` converts one colour per lattice point — and said rather than assumed.
        if let Some(lattice) = pdf_render::PatchGrid::new(cells, colours.into()) {
            PatchCorners::Grid(lattice)
        } else {
            refinement.coarse = true;
            PatchCorners::Colours(converted)
        }
    }

    /// The conversion of the bilinear mix of `corners` at every point of a lattice of `cells`,
    /// `u`-major.
    #[expect(
        clippy::cast_precision_loss,
        reason = "lattice indices bounded by MAX_PATCH_GRID_CELLS, exact in an f32"
    )]
    fn lattice_colours(&self, corners: &[Components; 4], cells: (u32, u32)) -> Vec<Color> {
        let mut colours = Vec::with_capacity(
            (cells.0 as usize)
                .saturating_add(1)
                .saturating_mul((cells.1 as usize).saturating_add(1)),
        );
        for i in 0..=cells.0 {
            for j in 0..=cells.1 {
                let (u, v) = (i as f32 / cells.0 as f32, j as f32 / cells.1 as f32);
                colours.push(self.colour_of(&bilinear(corners, u, v)));
            }
        }
        colours
    }

    /// Whether some cell of the lattice `colours` of `cells` bends past `tolerance` along `u`,
    /// and whether some cell bends along `v` — [`Self::patch_colours`]'s five-point question.
    #[expect(
        clippy::cast_precision_loss,
        reason = "lattice indices bounded by MAX_PATCH_GRID_CELLS, exact in an f32"
    )]
    fn bends(
        &self,
        corners: &[Components; 4],
        cells: (u32, u32),
        colours: &[Color],
        tolerance: f32,
    ) -> (bool, bool) {
        let stride = (cells.1 as usize).saturating_add(1);
        let at = |i: u32, j: u32| {
            colours
                .get(
                    (i as usize)
                        .saturating_mul(stride)
                        .saturating_add(j as usize),
                )
                .copied()
                .unwrap_or(Color::BLACK)
        };
        let (mut along_u, mut along_v) = (false, false);
        for i in 0..cells.0 {
            for j in 0..cells.1 {
                let (i1, j1) = (i.saturating_add(1), j.saturating_add(1));
                // `bilinear`'s order: (0,0), (0,1), (1,1), (1,0).
                let cell = [at(i, j), at(i, j1), at(i1, j1), at(i1, j)];
                let off = |s: f32, t: f32| {
                    let (u, v) = (
                        (i as f32 + s) / cells.0 as f32,
                        (j as f32 + t) / cells.1 as f32,
                    );
                    let top = mix_colour(cell[0], cell[1], t);
                    let bottom = mix_colour(cell[3], cell[2], t);
                    !within(
                        self.colour_of(&bilinear(corners, u, v)),
                        mix_colour(top, bottom, s),
                        tolerance,
                    )
                };
                if !along_u && (off(0.5, 0.0) || off(0.5, 1.0)) {
                    along_u = true;
                }
                if !along_v && (off(0.0, 0.5) || off(1.0, 0.5)) {
                    along_v = true;
                }
                if !along_u && !along_v && off(0.5, 0.5) {
                    (along_u, along_v) = (true, true);
                }
                if along_u && along_v {
                    return (true, true);
                }
            }
        }
        (along_u, along_v)
    }

    /// Emits `vertices` as one triangle where a rasteriser's linear interpolation between
    /// `colours` stays within §10.7.3's tolerance of §8.7.4.4's answer, and as four otherwise,
    /// each asked the same question.
    ///
    /// The question is asked at the three edge midpoints and the centroid: the clause's colour
    /// there is the conversion of the interpolated components, the rasteriser's is the same mix
    /// of the converted corners, and §10.7.3 says how the two are compared — "\[t]he error shall
    /// be measured for each colour component, and the maximum independent error shall be used."
    /// Four points see a conversion that curves across the triangle; what they cannot see is
    /// one that steps between them, which the clause's NOTE 1 already concedes of a sampled
    /// function. A triangle whose corners state one colour is emitted unasked, since nothing
    /// between them can differ.
    ///
    /// The four children are emitted in a fixed order, and the parent's place in the mesh's
    /// order is the place all four take: §8.7.4.5.7's precedence between patches, and within
    /// one, is by emission order, and a subdivision keeps it.
    fn refine(
        &self,
        vertices: [Vertex<Components>; 3],
        colours: [Color; 3],
        depth: usize,
        out: &mut Vec<Triangle>,
        refinement: &mut Refinement,
    ) {
        let emit = |out: &mut Vec<Triangle>, vertices: &[Vertex<Components>; 3]| {
            out.push(Triangle {
                points: [vertices[0].point, vertices[1].point, vertices[2].point],
                corners: Corners::Colours(colours),
            });
        };
        let [a, b, c] = &vertices;
        if a.corner.0 == b.corner.0 && b.corner.0 == c.corner.0 {
            emit(out, &vertices);
            return;
        }

        let midpoints = [a.midpoint(b), b.midpoint(c), c.midpoint(a)];
        let midpoint_colours = midpoints
            .each_ref()
            .map(|vertex| self.colour_of(&vertex.corner));
        let centroid = Components(
            a.corner
                .0
                .iter()
                .zip(&b.corner.0)
                .zip(&c.corner.0)
                .map(|((x, y), z)| (x + y + z) / 3.0)
                .collect(),
        );
        let centroid_colour = self.colour_of(&centroid);
        let tolerance = self.tolerance();
        let along_edges = [(0, 1), (1, 2), (2, 0)].into_iter().all(|(from, to)| {
            within(
                midpoint_colours[from],
                mix_colour(colours[from], colours[to], 0.5),
                tolerance,
            )
        });
        // A third of the way from the midpoint of one edge to the opposite corner is the
        // centroid, and a rasteriser's colour there is the same mix of the corner colours.
        let across = within(
            centroid_colour,
            mix_colour(
                mix_colour(colours[0], colours[1], 0.5),
                colours[2],
                1.0 / 3.0,
            ),
            tolerance,
        );
        if along_edges && across {
            emit(out, &vertices);
            return;
        }
        if depth >= MAX_REFINEMENT_DEPTH || out.len() >= REFINED_TRIANGLES {
            refinement.coarse = true;
            emit(out, &vertices);
            return;
        }

        let [a, b, c] = vertices;
        let [ab, bc, ca] = midpoints;
        let [ab_colour, bc_colour, ca_colour] = midpoint_colours;
        let deeper = depth.saturating_add(1);
        self.refine(
            [a, ab.clone(), ca.clone()],
            [colours[0], ab_colour, ca_colour],
            deeper,
            out,
            refinement,
        );
        self.refine(
            [ab.clone(), b, bc.clone()],
            [ab_colour, colours[1], bc_colour],
            deeper,
            out,
            refinement,
        );
        self.refine(
            [ca.clone(), bc.clone(), c],
            [ca_colour, bc_colour, colours[2]],
            deeper,
            out,
            refinement,
        );
        self.refine(
            [ab, bc, ca],
            [ab_colour, bc_colour, ca_colour],
            deeper,
            out,
            refinement,
        );
    }

    /// Maps a raw sample onto the range `/Decode` gives for that position.
    fn decode_at(&self, index: usize, raw: u32, width: u32) -> f32 {
        let (low, high) = self.decode.get(index).copied().unwrap_or((0.0, 1.0));
        let max = if width >= 32 {
            f64::from(u32::MAX)
        } else {
            f64::from((1u32 << width).saturating_sub(1))
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a sample is at most 32 bits, exact in f64 and bounded after scaling"
        )]
        let fraction = (f64::from(raw) / max) as f32;
        low + fraction * (high - low)
    }

    fn read_point(&self, bits: &mut BitReader<'_>) -> Option<Point> {
        let x = bits.read(self.coordinate_bits)?;
        let y = bits.read(self.coordinate_bits)?;
        Some(Point::new(
            self.decode_at(0, x, self.coordinate_bits),
            self.decode_at(1, y, self.coordinate_bits),
        ))
    }

    /// Where a decoded parametric value sits in the range `/Decode` gives it.
    ///
    /// Table 81 makes that range the function's input interval — "\[e]ach input value shall be
    /// forced into the range interval specified for the corresponding colour component in the
    /// shading dictionary's Decode array" — and [`Self::ramp`] samples the function across it,
    /// so a corner carries its position in the range rather than the value itself. A range of
    /// zero width states one colour for the whole mesh, and every corner is at its start.
    fn fraction_of_range(&self, value: f32) -> f32 {
        let (low, high) = self.parameter_range();
        let span = high - low;
        if span.abs() <= f32::EPSILON {
            return 0.0;
        }
        (value - low) / span
    }

    /// The `/Decode` pair the parametric value is mapped onto, which is the third.
    fn parameter_range(&self) -> (f32, f32) {
        self.decode.get(2).copied().unwrap_or((0.0, 1.0))
    }

    /// The shading's `/Function`, sampled across the range `/Decode` gives its input.
    ///
    /// The same construction as an axial or radial shading's ramp, and for the same reason:
    /// a display list holds no PDF functions, so the function is evaluated here and crosses
    /// as samples. Its own discontinuities are sampled *across* rather than averaged over,
    /// which is what a type 3 stitching function with equal `/Bounds` needs.
    fn ramp(&self) -> Ramp {
        let (low, high) = self.parameter_range();
        let span = high - low;
        let breaks = crate::shading::breakpoints_over(self.functions, low, high);
        Ramp::sample_across_at(self.colouring.resolution, &breaks, |t| {
            self.colour_of_parameter(low + t * span)
        })
    }

    /// The colour the shading's functions give one parametric value.
    fn colour_of_parameter(&self, parameter: f32) -> Color {
        let mut components = Vec::new();
        for function in self.functions {
            components.extend(function.eval(&[parameter]));
        }
        self.colouring.into.paint(self.space, &components)
    }

    /// Reads a vertex, including the byte padding each one carries in a triangle mesh.
    fn read_vertex<C: Corner>(
        &self,
        bits: &mut BitReader<'_>,
        with_flag: bool,
    ) -> Option<(u8, Vertex<C>)> {
        let flag = if with_flag {
            // Only the low two bits of an edge flag are meaningful, whatever width the
            // dictionary gave it.
            u8::try_from(bits.read(self.flag_bits)? & 0b11).unwrap_or(0)
        } else {
            0
        };
        let point = self.read_point(bits)?;
        let corner = C::read(self, bits)?;
        // "Each set of vertex data shall occupy a whole number of bytes."
        bits.align();
        Some((flag, Vertex { point, corner }))
    }

    /// Type 4: a strip whose edge flags say which two earlier vertices each triangle keeps.
    ///
    /// The second half of the answer is why the reading stopped: the stream's end,
    /// [`MAX_TRIANGLES`] with a vertex still to come, or a [`MeshFault`] — see [`read`] for what
    /// is done with it. Every vertex is padded to a whole byte, so a stream of whole triangles
    /// ends on a vertex's last byte, and any byte after it begins a triangle the stream does not
    /// finish.
    fn free_form<C: Corner>(
        &self,
        bits: &mut BitReader<'_>,
        refinement: &mut Refinement,
    ) -> (Vec<Triangle>, Stop) {
        let mut triangles = Vec::new();
        // The previous two triangles' vertices, in the specification's `va`, `vb`, `vc`.
        let mut previous: Option<[Vertex<C>; 3]> = None;

        let stop = loop {
            if bits.remaining() == 0 {
                break Stop::End;
            }
            let Some((flag, vertex)) = self.read_vertex(bits, true) else {
                break Stop::Fault(MeshFault::PartTriangle);
            };
            // The bound is tested *after* a vertex has been read rather than before, so that
            // the stop says a vertex was dropped rather than that the count reached a number:
            // a stream whose last vertex lands exactly on the bound is complete (trap 11).
            if triangles.len() >= MAX_TRIANGLES {
                break Stop::Bound("max_mesh_triangles");
            }
            let corners = match (flag, previous) {
                // A new triangle needs two more vertices, whose own flags are ignored.
                (0, _) => {
                    let (Some((_, second)), Some((_, third))) =
                        (self.read_vertex(bits, true), self.read_vertex(bits, true))
                    else {
                        break Stop::Fault(MeshFault::PartTriangle);
                    };
                    [vertex, second, third]
                }
                // Flag 1 keeps the previous triangle's `vb` and `vc`; flag 2 keeps `va`
                // and `vc`. Reversing these produces a mesh with folded triangles.
                (1, Some([_, b, c])) => [b, c, vertex],
                (2, Some([a, _, c])) => [a, c, vertex],
                (1 | 2, None) => {
                    break Stop::Fault(MeshFault::ContinuationWithNothingToContinue {
                        flag: u32::from(flag),
                    });
                }
                // `read_vertex` keeps two bits, so what is left is Table 81's excluded 3.
                _ => break Stop::Fault(MeshFault::EdgeFlagNotAdmitted),
            };
            C::emit(self, corners.clone(), &mut triangles, refinement);
            previous = Some(corners);
        };
        (triangles, stop)
    }

    /// Type 5: rows of a lattice, with triangles between consecutive rows.
    ///
    /// The second half of the answer is why the reading stopped: the stream's end,
    /// [`MAX_TRIANGLES`] with a whole row still to come, or a row the stream does not finish —
    /// see [`read`] for what is done with it.
    fn lattice<C: Corner>(
        &self,
        bits: &mut BitReader<'_>,
        per_row: usize,
        refinement: &mut Refinement,
    ) -> (Vec<Triangle>, Stop) {
        let mut rows: Vec<Vec<Vertex<C>>> = Vec::new();
        // Table 82's `/VerticesPerRow` is the file's number and the stream's bits are what can
        // carry it: a row is reserved for no more vertices than the bits left could hold, each at
        // least its two coordinates wide, so a width of 2^60 over a few bytes reserves a few
        // vertices rather than overflowing the reservation's byte count (review 2495, L09; ADR
        // 4329).
        let least_vertex_bits = usize::try_from(self.coordinate_bits.saturating_mul(2))
            .unwrap_or(usize::MAX)
            .max(1);
        let stop = loop {
            // A vertex is padded to a whole byte here as in type 4, so the stream's end is a
            // row's end exactly where it holds a whole number of rows.
            if bits.remaining() == 0 {
                break Stop::End;
            }
            let carried = bits.remaining().checked_div(least_vertex_bits).unwrap_or(0);
            let mut row = Vec::with_capacity(per_row.min(carried));
            for _ in 0..per_row {
                let Some((_, vertex)) = self.read_vertex(bits, false) else {
                    break;
                };
                row.push(vertex);
            }
            if row.len() < per_row {
                break Stop::Fault(MeshFault::PartRow);
            }
            // Tested with a complete row in hand, for [`free_form`]'s reason: the stop then
            // says a row was dropped rather than that a count was reached.
            if rows.len().saturating_mul(per_row) > MAX_TRIANGLES {
                break Stop::Bound("max_mesh_triangles");
            }
            rows.push(row);
        };

        let mut triangles = Vec::new();
        for pair in rows.windows(2) {
            let (upper, lower) = (&pair[0], &pair[1]);
            for column in 0..per_row.saturating_sub(1) {
                let next = column.saturating_add(1);
                let (Some(a), Some(b), Some(c), Some(d)) = (
                    upper.get(column),
                    upper.get(next),
                    lower.get(column),
                    lower.get(next),
                ) else {
                    continue;
                };
                C::emit(
                    self,
                    [a.clone(), b.clone(), c.clone()],
                    &mut triangles,
                    refinement,
                );
                C::emit(
                    self,
                    [b.clone(), d.clone(), c.clone()],
                    &mut triangles,
                    refinement,
                );
            }
        }
        (triangles, stop)
    }

    /// Types 6 and 7: Bézier patches, as the patches a device draws.
    ///
    /// The patches are kept in the order the stream states them, which is what ISO 32000-2
    /// §8.7.4.5.7's other overlap rule asks for — "\[i]f one patch overlaps another, the patch
    /// that appears later in the data stream shall paint over the earlier one" — given that a
    /// mesh is painted in this order. `pdf_render::SurfacePatch::tessellate` owns the rule for an
    /// overlap *within* one patch.
    ///
    /// The third member of the answer is why the reading stopped: the stream's end,
    /// [`MAX_PATCHES`] with a patch still to come, or a [`MeshFault`] — see [`read`] for what is
    /// done with it. A patch is not padded to a byte (the note below), so the last patch may end
    /// inside the stream's last byte, and fewer than eight bits left are that byte's padding
    /// rather than a patch begun.
    fn patches<C: Corner>(
        &self,
        bits: &mut BitReader<'_>,
        tensor: bool,
        refinement: &mut Refinement,
    ) -> (Vec<Triangle>, Option<PatchMesh>, Stop) {
        let boundary = 12usize;
        let total = if tensor { 16 } else { boundary };

        let mut deferred: Vec<SurfacePatch> = Vec::new();
        let mut previous: Option<([Point; 16], [C; 4])> = None;

        let stop = loop {
            if bits.remaining() < 8 {
                break Stop::End;
            }
            let Some(flag) = bits.read(self.flag_bits) else {
                break Stop::Fault(MeshFault::PartPatch);
            };
            // Tested with a patch's flag in hand, for [`free_form`]'s reason: the stop then
            // says a patch was dropped rather than that a count was reached.
            if deferred.len() >= MAX_PATCHES {
                break Stop::Bound("max_mesh_patches");
            }
            let flag = flag & 0b11;

            // A continuation reuses four points and two corners from the previous patch's
            // named edge, so only the rest is in the stream.
            let (mut points, mut corners, start, corner_start) = match (flag, previous.as_ref()) {
                (0, _) => (
                    [Point::new(0.0, 0.0); 16],
                    std::array::from_fn(|_| C::placeholder()),
                    0,
                    0,
                ),
                (_, Some((last, last_corners))) => {
                    let (edge, shared) = shared_edge(flag, last, last_corners);
                    let mut points = [Point::new(0.0, 0.0); 16];
                    for (slot, point) in points.iter_mut().zip(edge.iter()) {
                        *slot = *point;
                    }
                    let mut corners: [C; 4] = std::array::from_fn(|_| C::placeholder());
                    let [first, second] = shared;
                    corners[0] = first;
                    corners[1] = second;
                    (points, corners, 4, 2)
                }
                (_, None) => {
                    break Stop::Fault(MeshFault::ContinuationWithNothingToContinue { flag });
                }
            };

            let mut complete = true;
            for slot in points.iter_mut().take(total).skip(start) {
                let Some(point) = self.read_point(bits) else {
                    complete = false;
                    break;
                };
                *slot = point;
            }
            if !complete {
                break Stop::Fault(MeshFault::PartPatch);
            }
            for slot in corners.iter_mut().skip(corner_start) {
                let Some(corner) = C::read(self, bits) else {
                    complete = false;
                    break;
                };
                *slot = corner;
            }
            if !complete {
                break Stop::Fault(MeshFault::PartPatch);
            }
            // A patch's data is *not* padded to a byte boundary, unlike a vertex's, and that
            // is a reading rather than an omission. §8.7.4.5.5's padding sentence is about a
            // vertex — "[e]ach set of vertex data shall occupy a whole number of bytes. If the
            // total number of bits required is not divisible by 8, the last data byte for each
            // vertex is padded at the end" — and §8.7.4.5.7 states that a patch is laid out
            // differently for exactly this reason: "[a]ll of a patch's control points shall be
            // given first, followed by the colour values for its corners. This differs from a
            // triangle mesh (shading types 4 and 5), in which the coordinates and colour of
            // each vertex are given together." A patch has no vertices, so the sentence it
            // cross-refers to has nothing in a patch to apply to, and the clause says nothing
            // else about alignment. No document in `doc/pdf.js/test/pdfs` or in the four
            // `doc/corpora/` submodules — 1249 files, holding nine distinct type 6 or 7
            // shadings between them — can tell the two readings apart: every one of the nine
            // states `/BitsPerFlag 8` with coordinate and component widths that are whole
            // bytes, so each patch's own total is a whole number of bytes either way. A file
            // with `/BitsPerFlag 2` would be the witness that decides it.

            deferred.push(SurfacePatch {
                net: control_grid(&points, tensor),
                corners: C::deferred(self, &corners, refinement),
            });
            previous = Some((points, corners));
        };

        // Every patch travels, so one sequence decides the paint order §8.7.4.5.7 makes the
        // precedence between patches that overlap (ADRs 1217, 2546).
        let patches = (!deferred.is_empty()).then(|| PatchMesh {
            patches: deferred.into(),
            smoothness: self.tolerance(),
        });
        // A lattice the triangle budget's share cannot step once a cell is drawn linear across
        // the conversions it holds, which is this mesh drawn coarser than the tolerance asked.
        if patches.as_ref().is_some_and(PatchMesh::outgrows_its_share) {
            refinement.coarse = true;
        }
        (Vec::new(), patches, stop)
    }
}

impl BitReader<'_> {
    /// Advances to the next byte boundary.
    fn align(&mut self) {
        let over = self.position() % 8;
        if over != 0 {
            let padding = 8usize.saturating_sub(over);
            let _ = self.read(u32::try_from(padding).unwrap_or(0));
        }
    }
}

/// The points and corners a continuation patch inherits from its predecessor.
///
/// The indices come straight from Table 84: flag 1 continues along the previous patch's
/// second edge, flag 2 its third, flag 3 its fourth.
fn shared_edge<C: Corner>(
    flag: u32,
    points: &[Point; 16],
    corners: &[C; 4],
) -> ([Point; 4], [C; 2]) {
    let pick = |indices: [usize; 4]| {
        [
            points[indices[0]],
            points[indices[1]],
            points[indices[2]],
            points[indices[3]],
        ]
    };
    match flag {
        1 => (pick([3, 4, 5, 6]), [corners[1].clone(), corners[2].clone()]),
        2 => (pick([6, 7, 8, 9]), [corners[2].clone(), corners[3].clone()]),
        _ => (
            pick([9, 10, 11, 0]),
            [corners[3].clone(), corners[0].clone()],
        ),
    }
}

/// Arranges a patch's control points into the 4×4 grid a tensor surface is evaluated over.
///
/// The stream gives the twelve boundary points anticlockwise from one corner, then — for a
/// tensor patch — the four interior ones. A Coons patch has no interior points, and the
/// specification defines them in terms of the boundary: the surface a Coons patch describes
/// *is* a tensor patch with these interiors, so both are drawn by one piece of code.
fn control_grid(points: &[Point; 16], tensor: bool) -> [[Point; 4]; 4] {
    let mut grid = [[Point::new(0.0, 0.0); 4]; 4];
    // The boundary, in the order the stream gives it.
    let edge = [
        (0, 0, 0),
        (1, 0, 1),
        (2, 0, 2),
        (3, 0, 3),
        (4, 1, 3),
        (5, 2, 3),
        (6, 3, 3),
        (7, 3, 2),
        (8, 3, 1),
        (9, 3, 0),
        (10, 2, 0),
        (11, 1, 0),
    ];
    for (source, row, column) in edge {
        grid[row][column] = points[source];
    }

    if tensor {
        grid[1][1] = points[12];
        grid[1][2] = points[13];
        grid[2][2] = points[14];
        grid[2][1] = points[15];
        return grid;
    }

    // The Coons interior, from the specification's own construction.
    let blend = |a: Point, b: Point, c: Point, d: Point, e: Point, f: Point, g: Point| {
        Point::new(
            (-4.0 * a.x + 6.0 * (b.x + c.x) - 2.0 * (d.x + e.x) + 3.0 * (f.x + g.x)) / 9.0,
            (-4.0 * a.y + 6.0 * (b.y + c.y) - 2.0 * (d.y + e.y) + 3.0 * (f.y + g.y)) / 9.0,
        )
    };
    let subtract = |point: Point, other: Point| Point::new(point.x - other.x, point.y - other.y);

    grid[1][1] = subtract(
        blend(
            grid[0][0], grid[0][1], grid[1][0], grid[0][3], grid[3][0], grid[3][1], grid[1][3],
        ),
        Point::new(grid[3][3].x / 9.0, grid[3][3].y / 9.0),
    );
    grid[1][2] = subtract(
        blend(
            grid[0][3], grid[0][2], grid[1][3], grid[0][0], grid[3][3], grid[3][2], grid[1][0],
        ),
        Point::new(grid[3][0].x / 9.0, grid[3][0].y / 9.0),
    );
    grid[2][1] = subtract(
        blend(
            grid[3][0], grid[3][1], grid[2][0], grid[3][3], grid[0][0], grid[0][1], grid[2][3],
        ),
        Point::new(grid[0][3].x / 9.0, grid[0][3].y / 9.0),
    );
    grid[2][2] = subtract(
        blend(
            grid[3][3], grid[3][2], grid[2][3], grid[3][0], grid[0][3], grid[0][2], grid[2][0],
        ),
        Point::new(grid[0][0].x / 9.0, grid[0][0].y / 9.0),
    );
    grid
}

/// Whether `actual` and `interpolated` agree to §10.7.3's `tolerance` in every channel — "the
/// maximum independent error shall be used".
fn within(actual: Color, interpolated: Color, tolerance: f32) -> bool {
    (actual.r - interpolated.r).abs() <= tolerance
        && (actual.g - interpolated.g).abs() <= tolerance
        && (actual.b - interpolated.b).abs() <= tolerance
        && (actual.a - interpolated.a).abs() <= tolerance
}

/// What a patch's interior carries, interpolated between its four corners.
///
/// Bilinear in whichever quantity the corners hold, which is the same rule §8.7.4.5.5 states
/// for a triangle: where the corners are parameters, this interpolates the parameter and the
/// function is called afterwards, at each device pixel, by the rasteriser.
fn bilinear<C: Corner>(corners: &[C; 4], u: f32, v: f32) -> C {
    let top = corners[0].mix(&corners[1], v);
    let bottom = corners[3].mix(&corners[2], v);
    top.mix(&bottom, u)
}
