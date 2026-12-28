//! Evaluating embedded ICC profiles.
//!
//! A third of real documents embed one. Until now they were discarded and the component
//! count used to guess a device space, which is the difference between rendering the
//! colours a document specifies and rendering colours that happen to have the same number
//! of numbers.
//!
//! # Why this is written here rather than taken from a library
//!
//! The part of ICC a PDF reader needs is small and well specified: take *n* components,
//! push them through curves and a multidimensional lookup table, and arrive at a
//! profile connection space. The lookup table is a sampled function interpolated
//! multilinearly — the same construction as a PDF type 0 function, which this crate
//! already implements — so the machinery was largely here already.
//!
//! The alternative was a C library, which `#![forbid(unsafe_code)]` and `CLAUDE.md`'s
//! rule about C dependencies both argue against for something parsing untrusted bytes off
//! a page. See `doc/adr/0009-icc-colour-management.md`.
//!
//! # What is implemented
//!
//! The `A2B0`, `A2B1` and `A2B2` transforms in all three encodings that occur — `mft1` and
//! `mft2` from ICC v2, `mAB ` from v4 — and the matrix/curve form that RGB and grey display
//! profiles use instead. Between them these cover every profile in the corpus.
//!
//! **And the other direction, since ADR 0796**: the `B2A1` or `B2A0` transform — "from CIE"
//! in ISO 32000-2 §8.6.5.5's words — in the same three encodings (`mBA ` for v4), which is
//! what a profile used as a *blending* colour space has to carry:
//!
//! > When such a space is used as the blending colour space for a transparency group in the
//! > transparent imaging model (see 11.3.4, "Blending colour space"; 11.4, "Transparency
//! > groups"; and 11.6.6, "Transparency group XObjects"), it shall have both "to CIE" ( AToB )
//! > and "from CIE" ( BToA ) information. This is because the group colour space shall be
//! > used as both the destination for objects being painted within the group and the source
//! > for the group's results.
//!
//! [`Profile::to_device`] is that destination route, and `crate::colour`'s press takes a colour
//! into a four-component `ICCBased` blending space through it (§11.6.6, §11.7.2).
//!
//! **Which of those three a colour goes through is the rendering intent's**, since ADR 1032:
//! [`A2b`] is the choice and [`Rendering`] is what carries it beside §8.6.5.9's black point
//! compensation, which is [`Profile::to_rgb_with`]'s and which [`Profile::to_device`] undoes.
//! **The `B2A` direction is the intent's as well**, since ADR 2757: §11.7.5.3's intent
//! "influences the conversion from a CIE-based colour space to a target colour space, taking
//! into account the target space's colour gamut", and the gamut mapping of an ICC conversion
//! is in its destination's table, so `Perceptual` goes in through `B2A0`, `Saturation` through
//! `B2A2` and the two colorimetric intents through `B2A1` — `Profile::inverse_for` is the choice,
//! with the fallback `Profile::route` takes for an intent the profile tabulates nothing for.
//!
//! **And the compensation is ISO 18619's own, since ADR 1253.** §8.6.5.9 states the `ON` case
//! by reference — "colour conversion shall be carried out according to the provisions in
//! ISO 18619" — and this crate carries out that document's procedure for a source profile
//! against the display: its vertex sets, its branch for an output-capable CMYK source, its
//! clamp, and its single scale and offset in PCSXYZ. The draft is held on this machine under a
//! single-reader licence, so it is cited by section and paraphrased and never quoted
//! (`doc/third-party-data.md`, ADR 0187). `Profile::source_black_point` is the entry point
//! and says what the procedure is, section by section.

use std::sync::{Arc, OnceLock};

use pdf_render::Color;
use pdf_syntax::{BoundClass, Cut, RepairClass, Site};

/// Largest profile this will parse, in bytes.
///
/// Real profiles run from a few hundred bytes to a few hundred kilobytes; the largest in
/// the corpus is 120 KB. This bounds what a hostile stream can make us allocate.
pub(crate) const MAX_PROFILE: usize = 1 << 24;

/// Largest colour lookup table, in entries.
///
/// A four-input table with 64 grid points would be sixteen million entries. This is the
/// decompression-bomb bound for colour management.
const MAX_CLUT: usize = 1 << 22;

pdf_syntax::bound_classes! {
    /// Bytes of one ICC profile this reader parses ([`MAX_PROFILE`]; §8.6.5.5).
    ICC_PROFILE_BYTES = "colour/icc-profile-bytes",
        "bytes, per ICC profile",
        "the profile is refused, and Table 65's /Alternate or the device space of /N stands in";
    /// Entries of one ICC profile's tag table ([`MAX_TAGS`]).
    ICC_TAGS = "colour/icc-tags",
        "tag table entries, per ICC profile",
        "the profile is refused, and Table 65's /Alternate or the device space of /N stands in";
    /// Entries of one colour lookup table in an ICC profile ([`MAX_CLUT`]).
    ICC_CLUT_ENTRIES = "colour/icc-clut-entries",
        "colour lookup table entries, per table of one ICC profile",
        "the profile is refused, and Table 65's /Alternate or the device space of /N stands in";
    /// Points of one sampled curve in an ICC profile ([`MAX_CURVE_POINTS`]).
    ICC_CURVE_POINTS = "colour/icc-curve-points",
        "points, per sampled curve of one ICC profile",
        "the profile is refused, and Table 65's /Alternate or the device space of /N stands in";
}

/// Most points one sampled `curv` tag may hold: 2^17, twice a 16-bit curve's every code.
const MAX_CURVE_POINTS: usize = 1 << 17;

/// The first of this reader's bounds a profile's reading reached, and what it asked for.
///
/// Kept beside the `Option` the parse returns, because the parse of a profile that is only applied
/// has no use for it, and the cut is owed to the document's channel (`doc/questions/A1746`, review
/// 2495's L08, ADR 5958).
#[derive(Debug, Clone, Copy)]
pub struct Overrun {
    /// The bound that was reached.
    pub bound: &'static BoundClass,
    /// How much the reading asked for.
    pub spent: u64,
    /// The bound's figure.
    pub limit: u64,
}

impl Overrun {
    /// The overrun of a stream whose filter was stopped at [`MAX_PROFILE`]: one byte more than the
    /// bound, which is all that is known of its length.
    pub(crate) fn inflating_past_a_profile() -> Self {
        // not a repair: this reader's own bound, widened.
        let limit = u64::try_from(MAX_PROFILE).unwrap_or(u64::MAX);
        Self {
            bound: &ICC_PROFILE_BYTES,
            spent: limit.saturating_add(1),
            limit,
        }
    }

    /// The cut this overrun is, recorded at `at` — the profile's stream, where the caller has one.
    pub fn cut_at(self, at: Site) -> Cut {
        Cut {
            bound: self.bound,
            at,
            spent: self.spent,
            limit: self.limit,
        }
    }
}

/// What reading a profile met beside the profile itself: [`Profile::parse_reporting`].
#[derive(Debug, Clone, Default)]
pub struct Met {
    /// The first of this reader's bounds the reading reached. It refused the profile where none was
    /// read, and otherwise a table of it that is not the transform a colour takes by default.
    pub over: Option<Overrun>,
    /// Where a profile that *is* read departs from the specification, each with what was read in
    /// its place, for a caller holding the document to record (ADR 10420).
    pub repaired: Vec<&'static RepairClass>,
}

/// Keeps the first overrun in `over` and refuses what reached it.
fn reached<T>(
    over: &mut Option<Overrun>,
    bound: &'static BoundClass,
    spent: usize,
    limit: usize,
) -> Option<T> {
    // not a repair: counts of this reader's own bounds, which saturate rather than wrap.
    over.get_or_insert(Overrun {
        bound,
        spent: u64::try_from(spent).unwrap_or(u64::MAX),
        limit: u64::try_from(limit).unwrap_or(u64::MAX),
    });
    None
}

/// Which of a profile's "to CIE" transforms a rendering intent selects.
///
/// ISO 32000-2 Table 69 names four intents and an ICC profile states at most three transforms,
/// so this is the mapping between them rather than a fourth copy of Table 69 — `pdf_model::content`
/// owns the names a file writes. Two clauses make the mapping the standard's rather than a
/// convention. §8.6.5.8 says where the names came from:
///
/// > These intents have been chosen to correspond to those defined by the International Color
/// > Consortium (ICC), an industry organisation that has developed standards for
/// > device-independent colour.
///
/// and §10.3.1 says whose arithmetic performs the conversion:
///
/// > Conversion from a CIE-based source colour to a CIE-based destination colour shall be
///
/// where Issue #181 (published on pdf-issues.pdfa.org) strikes `performed based on ISO
/// 15076-1:2010 (ICC.1:2010)` and writes *performed based on the appropriate ICC specification*
/// naming Table 66's profile versions, so both header versions 2.x and 4.x are in it.
///
/// That standard numbers the rendering intents (its clause 6.2) and gives `A2B0`, `A2B1` and
/// `A2B2` the device-to-connection transform of one intent each (its tag listing, clause 9.2).
/// There is no fourth tag, because it derives the absolute colorimetric intent from the
/// media-relative colorimetric one instead of tabulating it — so the fourth variant here is
/// the same table as [`A2b::Colorimetric`] with that derivation applied, which is what Table
/// 69 asks of the name: "no correction shall be made for the output medium's white point
/// (such as the colour of unprinted paper)". ICC.1:2022 — the ICC's own current text of the
/// same standard — writes the derivation out as its clause 6.3.2.2, Equations (4) to (6):
/// each connection-space tristimulus value is multiplied by the ratio of the profile's media
/// white point, its `wtpt` tag, to the connection space's own. [`Profile::to_xyz_with`]
/// performs it and [`Profile::to_device`] undoes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum A2b {
    /// `A2B0`: Table 69's `Perceptual`.
    Perceptual,
    /// `A2B1`: Table 69's `RelativeColorimetric`.
    ///
    /// The default, three times over: Table 51 makes `RelativeColorimetric` the graphics
    /// state's initial rendering intent, §8.6.5.8 makes it the answer to a name a processor
    /// does not recognise, and §11.4.7 makes it the page group's conversion.
    #[default]
    Colorimetric,
    /// `A2B1` scaled onto the profile's media white point: Table 69's `AbsoluteColorimetric`.
    ///
    /// The one variant that is a derivation rather than a tag. Its other half is §8.6.5.9's,
    /// which [`Rendering::new`] enforces: under this intent black point compensation is off.
    Absolute,
    /// `A2B2`: Table 69's `Saturation`.
    Saturation,
}

/// The two parameters §11.7.5.3 names that decide what a CIE-based colour becomes here.
///
/// > The rendering intent, black-generation, undercolour-removal and black point compensation
/// > parameters control certain colour conversions.
///
/// Black generation and undercolour removal are the other two and this tree evaluates neither
/// (§11.7.5.3's ledger row); these two travel together because they arrive together — the
/// intent decides the transform *and* can force the compensation off, which §8.6.5.9 states as
/// a property of an object rather than as one operator's effect on another.
///
/// Carried as one value rather than as two arguments for the reason `crate::colour::Conversion`
/// gives about its own contents: a conversion that can be built without one of its parameters
/// is one that will be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rendering {
    /// Which transform of a profile the intent in force selects.
    transform: A2b,
    /// Whether to compensate for the profile's black point, per §8.6.5.9.
    black_point: bool,
}

impl Default for Rendering {
    /// The colorimetric transform with compensation on: [`Rendering::compensating`].
    fn default() -> Self {
        Self::compensating()
    }
}

impl Rendering {
    /// The parameters an object states.
    ///
    /// One combination cannot be built, and it is §8.6.5.9's:
    ///
    /// > If the current render intent of an object is AbsColorimetric then the value of
    /// > UseBlackPtComp shall be treated as OFF .
    ///
    /// `pdf_model::content` asks that sentence over the object before it gets here; the type holds
    /// it too, so that no caller building a `Rendering` by hand can compensate under
    /// [`A2b::Absolute`].
    #[must_use]
    pub fn new(transform: A2b, black_point: bool) -> Self {
        Self {
            transform,
            black_point: black_point && transform != A2b::Absolute,
        }
    }

    /// The colorimetric transform with black point compensation on.
    ///
    /// What a caller has where the question is the colour space rather than the object: Table
    /// 51's initial intent, and `/UseBlackPtComp` `Default`, which §8.6.5.9 leaves to the
    /// processor and which this one compensates.
    #[must_use]
    pub fn compensating() -> Self {
        Self::new(A2b::Colorimetric, true)
    }

    /// The colorimetric transform with black point compensation off.
    #[must_use]
    pub fn without_black_point() -> Self {
        Self::new(A2b::Colorimetric, false)
    }

    /// Which transform of a profile this selects.
    #[must_use]
    pub fn transform(self) -> A2b {
        self.transform
    }

    /// Whether black point compensation applies.
    #[must_use]
    pub fn black_point(self) -> bool {
        self.black_point
    }

    /// The same intent, with compensation as `black_point` says.
    #[must_use]
    pub fn with_black_point(self, black_point: bool) -> Self {
        Self::new(self.transform, black_point)
    }
}

/// A parsed ICC profile, ready to convert colours.
///
/// A clone shares its tables, the ones parsed on first use included, with the profile it was cloned
/// from: [`Profile::of_its_own`] says what that is for.
#[derive(Debug, Clone)]
pub struct Profile {
    /// How many components a colour in this profile's space has.
    channels: usize,
    /// The valid range of each device component, and the interval this profile's own tables
    /// are indexed by.
    ///
    /// ISO 32000-2 §8.6.5.5 states it twice over and in that order. The prose under Table 67
    /// says the range "is a function of the colour space specified by the profile and is
    /// indicated in the ICC specification", and Table 68 prints it for the four data colour
    /// spaces Table 67 admits: the unit interval for `'GRAY'`, `'RGB '` and `'CMYK'`, and
    /// `L*: [0 100]`, `a*` and `b*: [-128 127]` for `'Lab '`. Table 65's `/Range` restates it
    /// from the file — "\[t]hese values shall match the information in the ICC profile" — and
    /// [`Profile::with_range`] is where a document's statement replaces this one.
    ///
    /// It is held on the profile rather than on `crate::colour::ColourSpace` because it is the
    /// profile's information travelling through PDF, and because it is what every table in
    /// here indexes by: [`Profile::encoded`] is the one place a device value crosses onto it.
    range: [(f32, f32); MAX_OUTPUTS],
    /// Whether the connection space is `Lab` rather than `XYZ`.
    lab_pcs: bool,
    /// Whether the *data* colour space is `'Lab '` rather than one of the three device ones.
    ///
    /// Kept because it decides two things long after the header has gone: that an `A2B`
    /// table's `mft` matrix does not apply — ISO 15076-1 section 10.10 confines it to a
    /// PCSXYZ input, and a "to CIE" table's input is the data colour space — and that
    /// [`Alternate`] must do the same when it parses its tag on first use.
    lab_data: bool,
    /// `A2B1`, or `A2B0` where the profile states no `A2B1`: the one [`A2b::Colorimetric`]
    /// selects outright, and the route [`Profile::route`] ends at for the other intents.
    colorimetric: Arc<Route>,
    /// `A2B0`, where the profile states one [`Profile::colorimetric`] did not already take.
    perceptual: Alternate,
    /// `A2B2`, where the profile states one.
    saturation: Alternate,
    /// The "from CIE" transform — `B2A1`, or `B2A0` — where the profile carries one.
    ///
    /// `None` for a profile that states none, which §8.6.5.5 permits of a profile used as a
    /// *source* space and forbids of one used as a blending space; a press without one keeps
    /// the right inverse of its own `A2B` that every press took before ADR 0796.
    ///
    /// This is the colorimetric intents' table, and the one [`Profile::inverse_for`] ends at for
    /// the other two.
    inverse: Option<Arc<Lut>>,
    /// Where the perceptual "from CIE" transform comes from: §11.7.5.3's `Perceptual` into
    /// this profile, and ISO/CD 18619 (2013) section 4.2.3's route for an output-capable source.
    perceptual_inverse: IntentInverse,
    /// Where the saturation "from CIE" transform, `B2A2`, comes from.
    saturation_inverse: IntentInverse,
    /// The medium's white in connection-space XYZ, which [`A2b::Absolute`] reproduces.
    ///
    /// ICC.1:2022 clause 9.2.36's `wtpt` tag: the media white point as chromatically adapted
    /// XYZ tristimulus values — except for a display profile, whose value the same clause fixes
    /// at the PCS illuminant rather than leaving to the tag (cited, not quoted: the ICC texts on
    /// this disk are read under a single-reader licence). [`Profile::parse`] says what a
    /// profile without the tag gets.
    media_white: [f32; 3],
    /// What distinguishes this profile's bytes from another's. See [`Profile::identity`].
    identity: u128,
    /// The bytes it was parsed from, where the caller kept them: [`Profile::with_source`].
    source: Option<Arc<[u8]>>,
}

/// One "to CIE" route: a transform and the black point of the space it reaches from.
///
/// The black point belongs to the route rather than to the profile because ISO/CD 18619 (2013)
/// section 4.2.3 computes it under the rendering intent, and the intent is what selects the
/// transform: a perceptual table already maps the medium's black onto the connection space's,
/// so the lightness [`Profile::source_black_point`] finds is the one the selected transform
/// produced and not another's.
#[derive(Debug, Clone)]
struct Route {
    /// How this route reaches the connection space.
    transform: Transform,
    /// ISO/CD 18619 (2013) section 4.2.3's `SourceBlackPoint`, as its L\* component alone.
    ///
    /// The draft discards the black point's chromaticity before use — only L\* reaches
    /// section 4.2.6's mapping — so one number is the whole of it. `None` for a profile whose
    /// darkest colour cannot be evaluated at all; a profile whose black *is* the connection
    /// space's black holds `Some(0.0)`, under which section 4.2.6 is the identity.
    ///
    /// Computed on first use rather than at parse, because finding it evaluates a table twice
    /// and, for an output-capable CMYK profile, parses a second one — costs a document that
    /// converts no colour through this profile should not pay (`CLAUDE.md` principle 2).
    black: OnceLock<Option<f32>>,
}

/// An `A2B` tag an intent other than [`A2b::Colorimetric`] selects, parsed on first use.
///
/// The tag's bytes are kept rather than its table, and `CLAUDE.md` principle 2 is why: a
/// document that states no intent of its own never reads this, and parsing every table a press
/// profile carries would put two CLUTs it will not use on the launch path of the first page
/// that names one. What the deferral costs instead is the tag's own bytes — a quarter of what
/// the parsed table would occupy, since a `Lut`'s samples are `f32` where the tag's are 8 or 16
/// bits — held until the profile is dropped.
///
/// `None` for a profile that states no such tag, and for one whose tag is the very bytes
/// [`Profile::colorimetric`] already took: a profile whose `A2B0` and `A2B1` point at one tag
/// is one table under two names, which is what Artifex's press profile does.
#[derive(Debug, Clone, Default)]
struct Alternate {
    /// The tag's bytes, or `None` where there is no table of this intent's own.
    tag: Option<Arc<[u8]>>,
    /// The parsed route, once something has asked for it. `Some(None)` for a tag that failed
    /// to parse, which [`Profile::route`] passes over like an absent one.
    route: Arc<OnceLock<Option<Route>>>,
}

/// Where a profile's perceptual (`B2A0`) or saturation (`B2A2`) "from CIE" transform comes from.
///
/// §11.7.5.3's intent selects the table a colour enters a press by (ADR 2757), and ISO/CD
/// 18619 (2013) section 4.2.3 asks for `B2A0` by name. This says which of two answers a given
/// profile has for one intent, without a second copy of a table both would share.
#[derive(Debug, Clone)]
enum IntentInverse {
    /// The profile states no tag of this intent's own apart from the one [`Profile::inverse`]
    /// already took, and [`Profile::inverse_for`] says which table answers instead.
    Inverse,
    /// The intent's tag is one of its own, kept as bytes and parsed on first use for
    /// [`Alternate`]'s reason. `Some(None)` in the cell is a tag that failed to parse, which
    /// falls back the way an absent one does.
    Own {
        /// The tag's bytes.
        tag: Arc<[u8]>,
        /// The parsed table, once something has asked for it.
        table: Arc<OnceLock<Option<Arc<Lut>>>>,
    },
}

/// How a profile gets from its own space to the connection space.
#[derive(Debug, Clone)]
enum Transform {
    /// Curves, a lookup table, and more curves. Used by CMYK and by most v4 profiles.
    Lut(Box<Lut>),
    /// Per-channel curves and a 3×3 matrix to XYZ, which is how display profiles work.
    Matrix {
        curves: Vec<Curve>,
        /// Columns are the red, green and blue colourants in XYZ.
        columns: [[f32; 3]; 3],
    },
    /// A single tone curve to the connection space's achromatic channel, which is how grey
    /// profiles work (ICC.1:2022 Annex F.2).
    Grey(Curve),
}

/// A colour lookup table with curves on either side.
///
/// The stages run in this order: [`Lut::matrix`], [`Lut::input`], [`Lut::offsets`],
/// [`Lut::mid`], the table, [`Lut::post_curves`], [`Lut::post_matrix`], [`Lut::output`]. A v2
/// `mft` table uses the first, second, the table and the last (ICC.1:2022 clauses 10.10 and
/// 10.11). A v4 `mBA ` — B curves, matrix, M curves, CLUT, A curves (clause 10.13.1) — uses
/// the second to the table and the last. A v4 `mAB ` — A curves, CLUT, M curves, matrix, B
/// curves (clause 10.12.1) — uses the second, the table and the last three. Every one of those
/// elements but the `mft` table may be absent, and an absent one is the identity: the clauses
/// say a zero offset means the operation is not performed.
#[derive(Debug, Clone)]
struct Lut {
    /// Applied to each input before the table is sampled.
    input: Vec<Curve>,
    /// A `mBA ` tag's 3×3 matrix and three offsets, applied after [`Lut::input`] and only
    /// to three inputs.
    offsets: Option<[f32; 12]>,
    /// A `mBA ` tag's M curves, applied after [`Lut::offsets`] and before the table.
    mid: Vec<Curve>,
    /// A `mAB ` tag's M curves, applied to the table's outputs.
    post_curves: Vec<Curve>,
    /// A `mAB ` tag's 3×3 matrix and three offsets, applied after [`Lut::post_curves`] and
    /// only to three outputs.
    post_matrix: Option<[f32; 12]>,
    /// Applied to each output last.
    output: Vec<Curve>,
    /// Grid points per input axis; empty for a v4 tag that states no CLUT, whose table stage
    /// passes each input through to the output of the same index.
    grid: Vec<usize>,
    /// How many values each grid point holds.
    outputs: usize,
    /// The samples, normalised to `0.0..=1.0`, with the *last* input varying fastest.
    samples: Vec<f32>,
    /// A matrix applied before the input curves, used only when the input is XYZ.
    matrix: Option<[f32; 9]>,
    /// How this table's outputs encode the connection space.
    encoding: Encoding,
}

/// A tone curve.
#[derive(Debug, Clone)]
enum Curve {
    /// The identity.
    None,
    /// A pure power law.
    Gamma(f32),
    /// Sampled at even intervals, interpolated linearly.
    Sampled(Vec<f32>),
    /// One of the ICC parametric forms, already reduced to its coefficients.
    ///
    /// The five types are the same function with progressively more terms, so they are
    /// stored as one shape rather than five variants.
    Parametric {
        kind: u16,
        /// `g, a, b, c, d, e, f` — unused terms are zero.
        values: [f32; 7],
    },
}

/// The heap bytes of a list of curves.
fn curves_bytes(curves: &[Curve]) -> usize {
    curves.iter().fold(0_usize, |total, curve| {
        total.saturating_add(curve.owned_bytes())
    })
}

impl Lut {
    /// The heap bytes of the table, its grid and its curves: [`Profile::owned_bytes`].
    fn owned_bytes(&self) -> usize {
        self.samples
            .len()
            .saturating_mul(size_of::<f32>())
            .saturating_add(self.grid.len().saturating_mul(size_of::<usize>()))
            .saturating_add(curves_bytes(&self.input))
            .saturating_add(curves_bytes(&self.mid))
            .saturating_add(curves_bytes(&self.post_curves))
            .saturating_add(curves_bytes(&self.output))
    }

    /// How many inputs the table reads: one curve each, whichever stage comes first.
    fn inputs(&self) -> usize {
        self.input.len()
    }
}

/// What one `f32` sample of a parsed table costs against the byte of a tag it was read from, at
/// most: a tag holds a sample in one byte (`mft1`) or more and a parsed table holds it in four.
const PARSED_BYTES_PER_TAG_BYTE: usize = size_of::<f32>();

/// The bytes a kept tag costs, and the most the table parsed from it can cost.
fn tag_and_parse_bytes(tag: &[u8]) -> usize {
    tag.len().saturating_mul(1 + PARSED_BYTES_PER_TAG_BYTE)
}

impl Alternate {
    /// The tag's bytes and what it can parse into: [`Profile::owned_bytes`].
    fn owned_bytes(&self) -> usize {
        self.tag.as_ref().map_or(0, |tag| tag_and_parse_bytes(tag))
    }
}

impl Curve {
    /// The heap bytes of a sampled curve; the other forms hold none.
    fn owned_bytes(&self) -> usize {
        match self {
            Self::Sampled(points) => points.len().saturating_mul(size_of::<f32>()),
            Self::None | Self::Gamma(_) | Self::Parametric { .. } => 0,
        }
    }

    fn apply(&self, x: f32) -> f32 {
        // Only the forms that index a table need their input clamped. `None` must be a
        // true identity: clamping there quietly destroyed connection-space values, which
        // are not confined to `0.0..=1.0` at all.
        if matches!(self, Self::None) {
            return x;
        }
        let x = x.clamp(0.0, 1.0);
        match self {
            Self::None => x,
            Self::Gamma(gamma) => x.powf(*gamma),
            Self::Sampled(points) => {
                let last = points.len().saturating_sub(1);
                if last == 0 {
                    return points.first().copied().unwrap_or(x);
                }
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "curve tables have at most 65535 entries, exact in f32"
                )]
                let scaled = x * last as f32;
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "scaled is clamped to 0..=last by x being clamped to 0..=1"
                )]
                let low = scaled.floor() as usize;
                let high = low.saturating_add(1).min(last);
                let t = scaled - scaled.floor();
                let a = points.get(low).copied().unwrap_or(0.0);
                let b = points.get(high).copied().unwrap_or(a);
                a + (b - a) * t
            }
            Self::Parametric { kind, values } => parametric(*kind, values, x),
        }
    }

    /// The input in `0.0..=1.0` at which this curve reaches `y`, for a curve that does not
    /// decrease — which every tone curve is, a tone curve being a monotone map of a device
    /// value onto light.
    ///
    /// A power law is inverted outright; the sampled and parametric forms by bisection over
    /// the unit interval, twenty-four halvings deep, which places the answer to within a
    /// sixteen-millionth — finer than any device value this crate is asked for. A `y` the
    /// curve never reaches lands on the end nearer it, which is the clamp §8.6.5.3 applies
    /// to a component "falling outside that range".
    fn invert(&self, y: f32) -> f32 {
        match self {
            Self::None => y.clamp(0.0, 1.0),
            Self::Gamma(gamma) if *gamma > 0.0 => y.clamp(0.0, 1.0).powf(1.0 / gamma),
            _ => {
                let (mut low, mut high) = (0.0f32, 1.0f32);
                for _ in 0..24 {
                    let middle = f32::midpoint(low, high);
                    if self.apply(middle) < y {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                f32::midpoint(low, high)
            }
        }
    }
}

/// The ICC parametric curve types, which are one function with more or fewer terms.
#[expect(
    clippy::many_single_char_names,
    reason = "g, a, b, c, d, e and f are the specification's own names for the \
              coefficients; renaming them would make this unreviewable against it"
)]
fn parametric(kind: u16, v: &[f32; 7], x: f32) -> f32 {
    let (g, a, b, c, d, e, f) = (v[0], v[1], v[2], v[3], v[4], v[5], v[6]);
    let power = |base: f32| {
        if base <= 0.0 { 0.0 } else { base.powf(g) }
    };
    let value = match kind {
        0 => power(x),
        1 => {
            if x >= -b / a {
                power(a * x + b)
            } else {
                0.0
            }
        }
        2 => {
            if x >= -b / a {
                power(a * x + b) + c
            } else {
                c
            }
        }
        3 => {
            if x >= d {
                power(a * x + b)
            } else {
                c * x
            }
        }
        4 => {
            if x >= d {
                power(a * x + b) + e
            } else {
                c * x + f
            }
        }
        // [`parse_curve`] keeps no other type, so this arm answers no colour.
        _ => x,
    };
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        x
    }
}

/// What [`Profile::identity`] returns: the byte length beside an FNV-1a hash of the bytes.
///
/// FNV-1a because it is four lines a reader can check and needs no dependency; the length is
/// carried in the high half so that two profiles of different sizes can never be confused
/// whatever their hashes do.
fn identity_of(data: &[u8]) -> u128 {
    // The 64-bit FNV-1a offset basis and prime, from the algorithm's own definition.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (u128::try_from(data.len()).unwrap_or(u128::MAX) << 64) | u128::from(hash)
}

/// Reads a big-endian `u16`.
fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]))
}

/// Reads a big-endian `u32`.
fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([
        *bytes.first()?,
        *bytes.get(1)?,
        *bytes.get(2)?,
        *bytes.get(3)?,
    ]))
}

/// Reads an `s15Fixed16Number`, ICC's fixed-point real.
fn fixed_at(data: &[u8], at: usize) -> Option<f32> {
    let raw = u32_at(data, at)?;
    #[expect(
        clippy::cast_possible_wrap,
        reason = "s15Fixed16 is a signed quantity stored in four bytes"
    )]
    let signed = raw as i32;
    #[expect(
        clippy::cast_precision_loss,
        reason = "the fractional part is 16 bits, well inside f32's mantissa"
    )]
    Some(signed as f32 / 65536.0)
}

/// The longest text this reads out of one of a profile's text tags.
///
/// A `desc` names the profile and a `cprt` states its terms of use; neither is prose. The bound
/// is here because a profile is untrusted bytes and its tags say how long they are (principle 3),
/// and it is generous enough that no real profile reaches it.
const MAX_TAG_TEXT: usize = 4096;

/// What a profile says about itself, read without building a transform.
///
/// The colour-management path never needs this and a *converter* does, which is why it is a
/// second entry point rather than fields on [`Profile`]. Two things live here:
///
/// - **The header's class and colour space**, at ISO 15076-1 section 7.2's fixed offsets. ISO
///   19005 restricts both of a PDF/A output intent's destination profile, so a program that adds
///   one has to be able to say which it has.
/// - **The `desc` and `cprt` tags.** The ICC's guidance is that a profile's copyright owner and
///   terms of use are identified in its header's creator field and in its `cprt` tag, which is
///   what `doc/pdf-a-conversion-limits.md` section 10.1 turns into a rule: a program handed
///   somebody else's press profile reads the tag and tells the user whose profile they are
///   embedding.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Identification {
    /// The profile/device class signature at offset 12 — `mntr` for a display, `prtr` for an
    /// output device.
    pub class: [u8; 4],
    /// The data colour space signature at offset 16 — `GRAY`, `RGB ` or `CMYK` for the three
    /// families a PDF names.
    pub space: [u8; 4],
    /// The version at offset 8, as major, minor and bug-fix; the second byte holds the last two
    /// in its high and low nibbles.
    pub version: (u8, u8, u8),
    /// The `desc` tag: what the profile calls itself.
    pub description: Option<String>,
    /// The `cprt` tag: who holds the copyright in it, and on what terms.
    pub copyright: Option<String>,
}

impl Identification {
    /// Reads what a profile says about itself, or `None` where the bytes are not a profile.
    ///
    /// The signature at offset 36 is what decides that, exactly as [`Profile::parse`] decides
    /// it: four bytes of arbitrary data would otherwise be judged on the four at offset 12.
    #[must_use]
    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() > MAX_PROFILE || data.get(36..40)? != b"acsp" {
            return None;
        }
        let class = signature_at(data, 12)?;
        let space = signature_at(data, 16)?;
        let coded = *data.get(9)?;
        let version = (*data.get(8)?, coded >> 4, coded & 0x0f);
        Some(Self {
            class,
            space,
            description: tag_text(data, *b"desc"),
            copyright: tag_text(data, *b"cprt"),
            version,
        })
    }

    /// The class, as text, for a report.
    #[must_use]
    pub fn class_name(&self) -> String {
        String::from_utf8_lossy(&self.class).trim().to_owned()
    }

    /// The colour space, as text, for a report.
    #[must_use]
    pub fn space_name(&self) -> String {
        String::from_utf8_lossy(&self.space).trim().to_owned()
    }
}

/// ICC.1 section 7.2.18's `Profile ID` field, bytes 84 to 99, where it states one.
///
/// The clause makes a zero field mean *no identifier has been calculated* rather than an
/// identifier that happens to be zero, so a field of sixteen zero bytes is `None` here and a
/// caller that wants the profile's identifier anyway computes it with [`computed_id`].
///
/// The field sits at the same bytes in both ICC editions this project holds, under this clause
/// number in ICC.1 and under section 7.2.20 in ICC.2, with the same meaning in each.
#[must_use]
pub fn stated_id(data: &[u8]) -> Option<[u8; 16]> {
    let bytes: [u8; 16] = data.get(84..100)?.try_into().ok()?;
    (bytes != [0; 16]).then_some(bytes)
}

/// ICC.1 section 7.2.18's calculation: the MD5 of the profile with three fields zeroed.
///
/// The clause states the method in one sentence, and every part of it is load-bearing — how much
/// of the bytes is hashed, and which runs inside them are replaced by zeros first. The digest is
/// RFC 1321's MD5. What is hashed is the whole profile, taken to be as long as the header's size
/// field says rather than as long as the buffer happens to be. Zeroed for the calculation are
/// three fields of the header: the profile flags at bytes 44 to 47, the rendering intent at bytes
/// 64 to 67, and the `Profile ID` field itself at bytes 84 to 99. Those three are what a profile
/// can be re-tagged in without becoming a different profile, which is why an identifier taken
/// this way survives being re-tagged.
///
/// Paraphrased rather than quoted, and deliberately: `doc/third-party-data.md` records that
/// neither ICC text's redistribution terms are established here, so this tree cites and
/// paraphrases them and reproduces neither.
///
/// # Where the reading comes from, since ISO 19005-4 names a text this project does not hold
///
/// ISO 19005-4 section 6.2.4.2 asks for the methodology of ISO 15076-1:2010 section 7.2.18, and
/// this project holds that document only as a front-matter preview. Two held texts state a method
/// under that subject, at that clause number and at ICC.2's own, and the two agree sentence for
/// sentence: ICC.1:2022 section 7.2.18 and ICC.2:2023 section 7.2.20. ICC.1:2022's foreword is
/// what closes the gap rather than an assumption — it says outright that it is an update to
/// ICC.1:2010, that ICC.1:2010 and ISO 15076-1:2010 are technically identical, and it lists the
/// technical changes it makes, none of which touches the profile header or this calculation.
///
/// **The method is not edition-invariant, so this is the later one and not a general one.**
/// ICC.1:2001-12 section 6.1.13 states a Profile ID at the same bytes and a different calculation:
/// it zeroes the rendering intent, the *device attributes* and the Profile ID, where the later
/// texts zero the profile *flags* in the attributes' place, and it does not state the method at all
/// — it points at a technical note on the ICC's web site. A caller judging a profile against the
/// edition that profile claims must therefore not apply this function to one claiming 4.0.0;
/// `pdf_archive`'s `IccEdition::profile_id_clause` is where that distinction is kept.
///
/// `None` where the size field claims more bytes than the profile has, which is a profile whose
/// header does not describe it; a caller comparing two profiles then has no value to compare and
/// answers *not identical*, which is the direction of error a conformance check wants.
#[must_use]
pub fn computed_id(data: &[u8]) -> Option<[u8; 16]> {
    let size = usize::try_from(u32_at(data, 0)?).ok()?;
    if !(HEADER_LEN..=MAX_PROFILE).contains(&size) {
        return None;
    }
    let profile = data.get(..size)?;
    // MD5 here is ICC.1 section 7.2.18's choice, not §12.8.3's: the profile identifier is a
    // content hash and nothing in it is a signature. It is computed with `md-5` directly rather
    // than through `pdf_signature::cms::Digest`, which is why this crate no longer reaches into
    // the signature stack for a hash function (ADR 1020).
    let mut hasher = <md5::Md5 as md5::Digest>::new();
    let zeros = [0u8; 16];
    for piece in [
        profile.get(..44)?,
        &zeros[..4],
        profile.get(48..64)?,
        &zeros[..4],
        profile.get(68..84)?,
        &zeros[..16],
        profile.get(100..)?,
    ] {
        <md5::Md5 as md5::Digest>::update(&mut hasher, piece);
    }
    <md5::Md5 as md5::Digest>::finalize(hasher)
        .as_slice()
        .try_into()
        .ok()
}

/// The sixteen bytes that identify a profile: the ones it states, or failing that the ones its
/// own contents give.
///
/// ISO 19005-4 section 6.2.4.2 states this order for deciding whether two `ICCBased` colour
/// spaces carry the same profile — the value of each profile's `Profile ID` field where it is
/// present and not zero, and otherwise a value calculated by ICC.1 section 7.2.18's method. The
/// order is the clause's rather than a preference: a profile that states an identifier is taken
/// at its word.
#[must_use]
pub fn profile_id(data: &[u8]) -> Option<[u8; 16]> {
    stated_id(data).or_else(|| computed_id(data))
}

/// Whether a profile's tag table names a tag, without reading what the tag holds.
///
/// The table is ISO 15076-1 section 7.3's — a count of entries at offset 128 and twelve bytes an
/// entry, of which the first four are the signature — and this walks the signatures alone. What
/// asks is a conformance check: ICC.1 clause 8 and ICC.2 clause 8 each list the tags a profile of
/// a given class shall contain, and *presence* is the whole of that question.
///
/// `false` for a table this cannot read, which keeps a truncated profile from being reported as
/// one that omits a required tag.
#[must_use]
pub fn has_tag(data: &[u8], signature: [u8; 4]) -> bool {
    let Some(count) = u32_at(data, 128).and_then(|count| usize::try_from(count).ok()) else {
        return false;
    };
    if count > MAX_TAGS {
        return false;
    }
    (0..count).any(|index| {
        132usize
            .checked_add(index.saturating_mul(12))
            .and_then(|at| signature_at(data, at))
            .is_some_and(|found| found == signature)
    })
}

/// The 128 bytes ICC.1 section 7.2.1 gives the profile header, before the tag table.
const HEADER_LEN: usize = 128;

/// The most tag table entries [`has_tag`] will walk.
///
/// The same bound [`Profile::parse`] puts on the table it walks, for the same reason: the count
/// is untrusted and a profile's tag table is a table of contents rather than a data structure.
const MAX_TAGS: usize = 1024;

/// One four-character signature out of the header.
fn signature_at(data: &[u8], at: usize) -> Option<[u8; 4]> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some([
        *bytes.first()?,
        *bytes.get(1)?,
        *bytes.get(2)?,
        *bytes.get(3)?,
    ])
}

/// The text one of a profile's tags carries, in whichever of three types states it.
///
/// The tag table is the same one [`Profile::parse`] walks — a count at offset 128 and twelve
/// bytes an entry — and the three types are the ones a `desc` or a `cprt` is written in:
///
/// - **`text`**, ISO 15076-1 section 10.22: seven-bit ASCII from offset 8, terminated by a NUL.
/// - **`mluc`**, section 10.13: a record count and a record size, then records naming a
///   language, a country, a length in bytes and an offset from the start of the tag, with the
///   strings themselves in UTF-16. The first record is taken, because what a report wants is the
///   notice rather than a language negotiation.
/// - **`desc`**, which is neither of those: it is ICC.1:1998-09's `textDescriptionType`,
///   withdrawn in the v4 texts and therefore in none this project holds. A v2 profile — the one
///   ISO 19005-2 section 6.2.4.2 admits, and the one this program ships — states its description
///   in it, so it is read here: a four-byte ASCII count at offset 8 and the string after it,
///   with the Unicode and `ScriptCode` blocks that follow ignored.
fn tag_text(data: &[u8], signature: [u8; 4]) -> Option<String> {
    let count = usize::try_from(u32_at(data, 128)?).ok()?;
    if count > MAX_TAGS {
        return None;
    }
    for index in 0..count {
        let at = 132usize.checked_add(index.checked_mul(12)?)?;
        if data.get(at..at.checked_add(4)?)? != signature {
            continue;
        }
        let offset = usize::try_from(u32_at(data, at.checked_add(4)?)?).ok()?;
        let length = usize::try_from(u32_at(data, at.checked_add(8)?)?).ok()?;
        let tag = data.get(offset..offset.checked_add(length)?)?;
        return match tag.get(0..4)? {
            b"text" => ascii_text(tag.get(8..)?),
            b"desc" => {
                let stated = usize::try_from(u32_at(tag, 8)?).ok()?;
                ascii_text(tag.get(12..12usize.checked_add(stated)?)?)
            }
            b"mluc" => multi_localized(tag),
            _ => None,
        };
    }
    None
}

/// A NUL-terminated run of ASCII, as a `text` and a `desc` tag both carry.
///
/// `None` where a byte is outside printable ASCII: the two types are defined over seven-bit
/// ASCII, and a tag holding anything else is not stating what this reads it for.
fn ascii_text(bytes: &[u8]) -> Option<String> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let text = bytes.get(..end)?;
    if text.len() > MAX_TAG_TEXT
        || !text
            .iter()
            .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
    {
        return None;
    }
    Some(String::from_utf8(text.to_vec()).ok()?.trim().to_owned())
}

/// The first record of a `multiLocalizedUnicodeType` tag, decoded from UTF-16.
fn multi_localized(tag: &[u8]) -> Option<String> {
    let records = usize::try_from(u32_at(tag, 8)?).ok()?;
    let size = usize::try_from(u32_at(tag, 12)?).ok()?;
    if records == 0 || size < 12 {
        return None;
    }
    let length = usize::try_from(u32_at(tag, 20)?).ok()?;
    let offset = usize::try_from(u32_at(tag, 24)?).ok()?;
    if length > MAX_TAG_TEXT || !length.is_multiple_of(2) {
        return None;
    }
    let bytes = tag.get(offset..offset.checked_add(length)?)?;
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_be_bytes);
    let text: String = char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .ok()?;
    Some(text.trim_end_matches('\0').trim().to_owned())
}

impl Profile {
    /// Parses a profile, returning `None` if it is not one this can evaluate.
    ///
    /// Every failure is a `None` rather than an error because the caller always has a
    /// fallback — the profile's `/Alternate` or a device space — and a document with an
    /// unreadable profile should still render.
    #[must_use]
    pub fn parse(data: &[u8]) -> Option<Self> {
        Self::parse_reporting(data, &mut Met::default())
    }

    /// [`Self::parse_reporting`] for a profile a document carries: where none is read, `met` holds
    /// why and nothing else, the class `colour/icc-profile-unusable` unless a bound of this reader's
    /// refused it or it is a sound one of a later version than ISO 32000-2 §8.6.5.5's Table 66
    /// names, which that clause itself has a reader replace.
    #[must_use]
    pub fn parse_stated(data: &[u8], met: &mut Met) -> Option<Self> {
        let parsed = Self::parse_reporting(data, met);
        if parsed.is_none() {
            // What a refused profile holds besides is no news: nothing of it is drawn.
            met.repaired.clear();
            if met.over.is_none() && !states_a_later_version(data) {
                met.repaired.push(&crate::repair::ICC_PROFILE_UNUSABLE);
            }
        }
        parsed
    }

    /// [`Self::parse`], keeping in `met` the bound of this reader's that refused the profile and
    /// the departures a profile that was read holds, so that a caller holding the document records
    /// both and says what stood between the profile and the page.
    ///
    /// **A profile is read where the transform a colour takes is whole, and refused where it is
    /// not.** A tone curve that is absent or is no curve, or a table that does not run from the
    /// profile's own components to three of the connection space, leaves no transform the profile
    /// states, and ISO 32000-2 §8.6.5.5's Table 65 names what is drawn then. What is *not* the
    /// transform taken — another intent's table, a table into the profile's space — is passed over
    /// where it is malformed, as ICC.1:2022 clause 8.10.2 passes over an absent one, and
    /// [`Met::repaired`] says so (ADR 10420).
    #[must_use]
    pub fn parse_reporting(data: &[u8], met: &mut Met) -> Option<Self> {
        let over = &mut met.over;
        if data.len() > MAX_PROFILE {
            return reached(over, &ICC_PROFILE_BYTES, data.len(), MAX_PROFILE);
        }
        // The header is 128 bytes and its signature sits at offset 36.
        if data.get(36..40)? != b"acsp" {
            return None;
        }
        // The four data colour spaces ISO 32000-2 §8.6.5.5 Table 67 admits, and the component
        // range each of them has. Every other Table 19 space is outside what Table 67 admits.
        //
        // `'Lab '` is a device space whose components are not confined to the unit interval a
        // profile's tables are indexed by, which is the whole of what made it harder than the
        // other three: the ICC lookup-table clauses define a Lab encoding for the
        // *connection-space* side of a table and say it does not reach the header's
        // data-colour-space field, so the scale a Lab device value lands on the table's input
        // by is not the ICC's to state. §8.6.5.5 states it — the prose under Table 67 and
        // Table 68's own row — and [`Profile::range`] carries it. ADR 1098.
        let (channels, lab_data) = match data.get(16..20)? {
            b"GRAY" => (1, false),
            b"RGB " => (3, false),
            b"CMYK" => (4, false),
            b"Lab " => (3, true),
            _ => return None,
        };
        let range = if lab_data { LAB_RANGE } else { UNIT_RANGE };
        let lab_pcs = match data.get(20..24)? {
            b"Lab " => true,
            b"XYZ " => false,
            _ => return None,
        };
        // The header's version (byte 8) decides no encoding: a tag's own type does, version 4's
        // tags and `lut8Type` reading PCSLAB one way and `lut16Type` another (ICC.1:2022
        // clauses 6.3.4.2 and 10.10).
        //
        // It decides one thing: ICC.2:2023 clause 7.2.18 lets a version 5 profile state a PCS
        // illuminant other than D50, and every table here is read against D50. §8.6.5.5: "A PDF
        // processor shall substitute the alternate colour space for embedded profiles conforming
        // to later ICC versions, if the PDF processor is not capable of properly processing the
        // embedded ICC profile." So such a profile is refused, which sends an `ICCBased` space to
        // the alternate the clause names — not a repair, the clause's own instruction. A
        // version 2 or 4 profile's field is D50 by ICC.1:2022 clause 7.2.16 and is not read.
        if states_a_later_version(data) && !states_d50(data) {
            return None;
        }
        // The class says what the tables run between, and §8.6.5.5's Table 67 admits the four that
        // run from a device to the connection space. In the other three ICC.1:2022 defines, the
        // same tag is another transform — `'link'` into a second device's space, `'abst'` from the
        // connection space to itself, and `'nmcl'` a list of names (clauses 8.6 to 8.9) — so no
        // table of theirs is evaluated. A field that names no class at all says nothing about the
        // tables, and the profile is read by what its tags are (ADR 10419).
        match data.get(12..16)? {
            b"scnr" | b"mntr" | b"prtr" | b"spac" => {}
            b"link" | b"abst" | b"nmcl" => return None,
            _ => met.repaired.push(&crate::repair::ICC_DEVICE_CLASS),
        }

        let tags = tag_directory(data, over)?;
        // Located before it is sliced, so that a tag can be recognised as one another tag
        // already took: two signatures pointing at one offset are one table under two names,
        // which is what [`Alternate`] refuses to keep a second copy of.
        let locate = |name: &[u8]| {
            tags.iter()
                .find(|(signature, ..)| *signature == name)
                .map(|(_, offset, length)| (*offset, *length))
        };
        let slice =
            |(offset, length): (usize, usize)| data.get(offset..offset.checked_add(length)?);
        let find = |name: &[u8]| locate(name).and_then(slice);

        // A perceptual or relative-colorimetric lookup table is the general form; the
        // matrix and curve tags are the shorthand display profiles use instead.
        // `A2B1` is the relative-colorimetric table, which is PDF's default rendering
        // intent; `A2B0` is perceptual and is only the fallback. Taking them the other way
        // round renders every dark colour too light — this profile's registration black
        // came out at (28,27,23) where every other reader shows (0,0,0).
        let colorimetric_at = locate(b"A2B1").or_else(|| locate(b"A2B0"));
        let transform = if let Some(at) = colorimetric_at {
            let table = slice(at)?;
            Transform::Lut(Box::new(lut_of(
                table,
                channels,
                (lab_pcs, lab_data),
                over,
            )?))
        } else if channels == 3 && !lab_data {
            // The matrix-and-curve shorthand is an `'RGB '` profile's: its stages are the
            // three colourant tags below, which a `'Lab '` profile does not carry. One with no
            // `A2B` table at all therefore fails to parse and falls to Table 65's `/Alternate`,
            // where a profile this reader cannot evaluate has always gone.
            matrix_of_tags(find, over)?
        } else if channels == 1 {
            Transform::Grey(parse_curve(find(b"kTRC")?, over)?)
        } else {
            return None;
        };

        let (inverse, perceptual_inverse, saturation_inverse) =
            from_pcs_tables(locate, slice, lab_pcs, channels);

        // The other two intents' tables, kept as bytes and parsed on first use. A tag that is
        // the one already taken is not kept: it would be a second parse of one table, and the
        // fallback answers it with the very route it would have built.
        let alternate = |name: &[u8]| Alternate {
            tag: locate(name)
                .filter(|at| Some(*at) != colorimetric_at)
                .and_then(slice)
                .filter(|tag| {
                    states_a_table(tag, false, channels) && matches!(body_of(tag), Body::Whole)
                })
                .map(Arc::from),
            route: Arc::default(),
        };
        let mut passed_over = false;
        for body in tables_beside_the_first(locate, slice, channels) {
            match body {
                Body::Whole => {}
                Body::Unread => passed_over = true,
                // A refusal of this reader's and no departure of the file's.
                Body::Past(bound, stated, admitted) => {
                    reached::<()>(over, bound, stated, admitted);
                }
            }
        }
        if passed_over {
            met.repaired.push(&crate::repair::ICC_TABLE_PASSED_OVER);
        }
        let media_white = media_white_of(data.get(12..16)?, find(b"wtpt"));

        let profile = Self {
            channels,
            range,
            lab_pcs,
            lab_data,
            colorimetric: Arc::new(Route {
                transform,
                black: OnceLock::new(),
            }),
            perceptual: alternate(b"A2B0"),
            saturation: alternate(b"A2B2"),
            inverse,
            perceptual_inverse,
            saturation_inverse,
            media_white,
            identity: identity_of(data),
            source: None,
        };
        Some(profile)
    }

    /// ISO/CD 18619 (2013) section 4.2.3's `SourceBlackPoint` for one route, as its L\*.
    ///
    /// ISO 32000-2 §8.6.5.9 states the `ON` case by reference and in one sentence: where
    /// `/UseBlackPtComp` is `ON`, "colour conversion shall be carried out according to the
    /// provisions in ISO 18619". This is that reference carried out on the source side. The
    /// ISO committee draft is held on this machine under a single-reader licence, so it is
    /// cited by section and paraphrased and never quoted (`doc/third-party-data.md`, ADR 0187).
    ///
    /// **Why a profile has a black point to compensate at all**: a press cannot make a colour
    /// as dark as a screen's black, so its darkest output is a very dark grey. Reproducing
    /// that literally leaves every black on the page washed out — Artifex's press profile puts
    /// registration black at (28,27,23), a visibly grey "black". PDF 2.0 Application Note 001
    /// (`doc/md/PDF20_AN001-BPC.md`, the one text in this family that is freely
    /// redistributable) states the goal as aligning the darkest colour the source data's space
    /// can describe with the darkest the output profile can produce.
    ///
    /// **The procedure, section by section.** Section 4.2.2.2's function `D` takes the darkest
    /// of a stated vertex set, compared by the L\* each vertex reaches through the profile
    /// under the rendering intent: two vertices for Gray and for RGB, and **four** for CMYK —
    /// paper, registration, black alone, and the three chromatic inks together. Section 4.2.3
    /// then branches on whether the source is an *output-capable* CMYK profile, meaning one
    /// carrying a transform from the connection space to its own (section 3.5): such a profile
    /// does not walk its device corners at all, and takes the connection space's own black
    /// through its perceptual "from CIE" transform instead. A CIELAB source's local black is
    /// the connection space's black outright. Whichever branch produced it, the local black is
    /// carried forward through the profile and its L\* clamped at 50.
    ///
    /// **That branch is the whole of the eleven levels ADR 0510 measured and ADR 1208
    /// mis-attributed.** Artifex's press profile carries a `B2A` and is therefore
    /// output-capable, so the draft sends it down the perceptual route — which is the
    /// construction Little CMS implements, and which `poppler`, `mupdf` and `ghostscript`
    /// therefore agree on; `hayro`'s CGATS profile carries no `B2A` at all, is not
    /// output-capable, and takes the vertex walk that this tree took for every profile, which
    /// is exactly the profile where this evaluator already landed with the other three. ADR
    /// 1253 has the measurement.
    ///
    /// The clamp at 50 is also what makes section 4.2.6's division safe: an L\* of 50 is a
    /// relative luminance of 0.1842, so its scale factor cannot exceed 1.226. This crate used
    /// to guard the division with a test of its own, arrived at from a defect rather than from
    /// the clause (ADR 0510), and the clause's own clamp replaces it.
    ///
    /// `None` where the route cannot be evaluated into a lightness at all. A profile whose
    /// black already *is* the connection space's black yields `Some(0.0)`, under which
    /// [`compensation`] is the identity.
    fn source_black_point(&self, transform: &Transform) -> Option<f32> {
        let local = self.local_black(transform)?;
        let lightness = lightness_of(self.connection(transform, &local));
        lightness
            .is_finite()
            .then(|| lightness.clamp(0.0, MAX_BLACK_LIGHTNESS))
    }

    /// Section 4.2.3's `LocalBlack` for this profile, in [`Profile::encoded`]'s components.
    ///
    /// The three branches the draft states, in its own order. The lower bound of zero on the
    /// lightness above and the clamp on each component here are this reader's, not the
    /// draft's: a table free to return anything cannot be allowed to hand the next step a
    /// number that is not a colour, and `CLAUDE.md` principle 3 is why that is stated rather
    /// than assumed.
    fn local_black(&self, transform: &Transform) -> Option<[f32; MAX_OUTPUTS]> {
        // A CIELAB source: the connection space's own black, in this profile's components.
        if self.lab_data {
            return Some(self.encoded(&[0.0, 0.0, 0.0]));
        }
        // An output-capable CMYK source: the connection space's black through the profile's
        // perceptual "from CIE" transform. The table's outputs are already on the unit
        // interval this profile's tables are indexed by, so nothing decodes them on the way.
        if self.channels == 4
            && let Some(table) = self.perceptual_from_pcs()
        {
            // The connection space's black is (0, 0, 0) under either PCS encoding — XYZ's
            // zero tristimulus and CIELAB's L\* = a\* = b\* = 0 are the same colour — so no
            // branch on [`Profile::lab_pcs`] is owed here, only the table's own encoding.
            let mut out = table.apply(&table.encoding.encode([0.0, 0.0, 0.0]), 3);
            for value in &mut out {
                *value = value.clamp(0.0, 1.0);
            }
            return Some(out);
        }
        // Section 4.2.2.2's `D`: the vertex of the stated set with the lowest L\*.
        //
        // **Which end of the device range is dark is a property of the space, not of the
        // profile**, and this crate read the subtractive answer for every space until ADR
        // 0510's fifth finding: full ink is black in CMYK, and every component at 1.0 is
        // *white* in RGB and GRAY. So an RGB scanner profile had its white point taken as its
        // black, and `2268885.pdf` in the `SafeDocs` crawl was drawn as a photographic
        // negative for that reason. The draft's vertex sets state both ends for both families
        // and let the lightness decide, which is the same answer with a clause behind it.
        self.vertices().into_iter().flatten().min_by(|left, right| {
            lightness_of(self.connection(transform, left))
                .total_cmp(&lightness_of(self.connection(transform, right)))
        })
    }

    /// Section 4.2.2.2's vertex set `V`, in [`Profile::encoded`]'s components.
    ///
    /// Two for Gray and RGB; four for CMYK, the two extra being black alone and the three
    /// chromatic inks together. [`Profile::parse`] admits exactly the four data colour spaces
    /// §8.6.5.5 Table 67 does, so the component count names the space with no header field to
    /// consult: one is `'GRAY'`, four is `'CMYK'`, and three is `'RGB '` unless
    /// [`Profile::lab_data`] says otherwise, which [`Profile::local_black`] answered first.
    fn vertices(&self) -> [Option<[f32; MAX_OUTPUTS]>; 4] {
        let mut paper = [0.0f32; MAX_OUTPUTS];
        let mut full = [0.0f32; MAX_OUTPUTS];
        for slot in full.iter_mut().take(self.channels.min(MAX_OUTPUTS)) {
            *slot = 1.0;
        }
        // `encoded` is the identity on the unit interval, which is Table 68's range for all
        // three device spaces; it is applied anyway so that a document's `/Range` cannot leave
        // a vertex off the range its own tables are indexed by.
        let on_range = |device: [f32; MAX_OUTPUTS]| Some(self.encoded(&device));
        if self.channels != 4 {
            paper[0] = 0.0;
            return [on_range(paper), on_range(full), None, None];
        }
        let black_alone = [0.0, 0.0, 0.0, 1.0];
        let chromatic = [1.0, 1.0, 1.0, 0.0];
        [
            on_range(paper),
            on_range(full),
            on_range(black_alone),
            on_range(chromatic),
        ]
    }

    /// The profile's perceptual "from CIE" transform, section 4.2.3's route for an
    /// output-capable CMYK source.
    ///
    /// `B2A0` where the profile states one, and [`Profile::inverse`] where it does not:
    /// section 3.5 makes a profile output-capable on its carrying *a* transform from the
    /// connection space to its own, so a profile stating only `B2A1` is output-capable and the
    /// table it states is the one it offers. `None` for a profile carrying neither, which
    /// sends [`Profile::local_black`] to the vertex walk.
    fn perceptual_from_pcs(&self) -> Option<&Lut> {
        self.own_or_inverse(&self.perceptual_inverse)
    }

    /// The "from CIE" table the rendering intent selects, which is §11.7.5.3's to choose.
    ///
    /// > The rendering intent influences the conversion from a CIE-based colour space to a
    /// > target colour space, taking into account the target space's colour gamut (the range
    /// > of colours it can reproduce).
    ///
    /// An ICC conversion's gamut mapping is its destination's `B2A` table, and ICC.1:2022 gives
    /// one table per intent: `B2A0` perceptual, `B2A1` colorimetric (relative, and absolute
    /// once the media white is applied, which [`Self::to_device`] does), `B2A2` saturation —
    /// the correspondence §8.6.5.8 states when it says its intents "have been chosen to
    /// correspond to those defined by the International Color Consortium". An intent whose
    /// table the profile does not state falls back in ICC.1:2022 clause 8.10.2's order, as
    /// [`Self::route`] says for the other direction. ADR 2757, ADR 3975.
    fn inverse_for(&self, transform: A2b) -> Option<&Lut> {
        match transform {
            A2b::Colorimetric | A2b::Absolute => self.inverse.as_deref(),
            A2b::Perceptual => self.perceptual_from_pcs(),
            A2b::Saturation => self
                .own_table(&self.saturation_inverse)
                .or_else(|| self.perceptual_from_pcs()),
        }
    }

    /// An intent's own "from CIE" table, parsed on first use, or [`Profile::inverse`].
    fn own_or_inverse<'a>(&'a self, own: &'a IntentInverse) -> Option<&'a Lut> {
        self.own_table(own).or(self.inverse.as_deref())
    }

    /// An intent's own "from CIE" table, parsed on first use; `None` where the profile states
    /// none of its own or states one this cannot read.
    fn own_table<'a>(&'a self, own: &'a IntentInverse) -> Option<&'a Lut> {
        let IntentInverse::Own { tag, table } = own else {
            return None;
        };
        table
            .get_or_init(|| {
                parse_lut(tag, self.lab_pcs, true, &mut None)
                    .filter(|parsed| parsed.inputs() == 3 && parsed.outputs == self.channels)
                    .map(Arc::new)
            })
            .as_deref()
    }

    /// This route's black point, computed on first use.
    fn black_of(&self, route: &Route) -> Option<f32> {
        *route
            .black
            .get_or_init(|| self.source_black_point(&route.transform))
    }

    /// The connection-space XYZ a colour maps to through `transform`, before compensation or
    /// transfer.
    ///
    /// `values` are [`Profile::encoded`]'s: this profile's components on the unit interval its
    /// tables index by, rather than the device values §8.6.5.5's range is stated in.
    fn connection(&self, transform: &Transform, values: &[f32]) -> [f32; 3] {
        let raw = match transform {
            Transform::Lut(lut) => {
                let out = lut.apply(values, self.channels);
                lut.encoding.decode([out[0], out[1], out[2]])
            }
            Transform::Matrix { curves, columns } => {
                let mut xyz = [0.0f32; 3];
                for (index, curve) in curves.iter().enumerate().take(3) {
                    let linear = curve.apply(values.get(index).copied().unwrap_or(0.0));
                    for (axis, out) in xyz.iter_mut().enumerate() {
                        *out += linear
                            * columns
                                .get(index)
                                .and_then(|column| column.get(axis))
                                .copied()
                                .unwrap_or(0.0);
                    }
                }
                return xyz;
            }
            // ICC.1:2022 Annex F.2: the curve's output is the connection space's achromatic
            // channel from 0 to 1, which multiplies the PCS white in the encoding the header
            // names. Under PCSXYZ that is Y times D50; under PCSLAB it is L* of 100 times it
            // with a* and b* zero, whose luminance is CIE lightness's inverse and not the
            // curve's value.
            Transform::Grey(curve) => {
                let achromatic = curve.apply(values.first().copied().unwrap_or(0.0));
                if self.lab_pcs {
                    return crate::colour::lab_to_xyz(achromatic * 100.0, 0.0, 0.0);
                }
                return [
                    achromatic * WHITE[0],
                    achromatic * WHITE[1],
                    achromatic * WHITE[2],
                ];
            }
        };
        if self.lab_pcs {
            crate::colour::lab_to_xyz(raw[0], raw[1], raw[2])
        } else {
            raw
        }
    }

    /// The route an intent selects, building it from the kept tag the first time one is asked
    /// for.
    ///
    /// **An intent whose table the profile does not state falls back in ICC.1:2022 clause
    /// 8.10.2's order**, which §10.3.1 makes the one that governs by handing CIE-to-CIE
    /// conversion to the ICC specification: the tag designated for the intent (step b), then
    /// `A2B0` (step c), then the tone curves and colourants (step d). So Saturation without
    /// `A2B2` is `A2B0`'s, and only then [`Profile::colorimetric`]'s. A tag this cannot read
    /// is passed over as an absent one is — the clause's own disposal of a tag whose element
    /// the CMM does not support. Step d's curves are [`Profile::colorimetric`] wherever the
    /// profile states neither table. A profile stating `A2B1` without `A2B0` has Perceptual
    /// and Saturation take `A2B1`: the clause's order has no step for that table, and Annex G
    /// requires `A2B0` of every profile that carries `A2B1`, so this is a choice for a profile
    /// the clauses do not describe (ADR 3975).
    fn route(&self, transform: A2b) -> &Route {
        match transform {
            A2b::Colorimetric | A2b::Absolute => None,
            A2b::Perceptual => self.own_route(&self.perceptual),
            A2b::Saturation => self
                .own_route(&self.saturation)
                .or_else(|| self.own_route(&self.perceptual)),
        }
        .unwrap_or(&self.colorimetric)
    }

    /// The route of an intent's own `A2B` tag, parsed on first use; `None` where the profile
    /// states no tag of the intent's own or states one this cannot read.
    fn own_route<'a>(&'a self, alternate: &'a Alternate) -> Option<&'a Route> {
        alternate
            .route
            .get_or_init(|| {
                let table = lut_of(
                    alternate.tag.as_ref()?,
                    self.channels,
                    (self.lab_pcs, self.lab_data),
                    &mut None,
                )?;
                Some(Route {
                    transform: Transform::Lut(Box::new(table)),
                    black: OnceLock::new(),
                })
            })
            .as_ref()
    }

    /// The same profile, holding the bytes it was parsed from.
    ///
    /// For a reader that has to hand the profile on rather than apply it: a print job asked for a
    /// document's own colours sends an `ICCBased` colour's components under these bytes (ADRs 4618
    /// and 4619). Shared, not copied — the caller's decoded stream is the one allocation — and held
    /// only where the caller asks, since a profile that is only applied needs none of it.
    /// `source` is trusted to be the bytes this profile was parsed from; nothing re-reads it.
    #[must_use]
    pub fn with_source(mut self, source: Arc<[u8]>) -> Self {
        self.source = Some(source);
        self
    }

    /// The same profile in an allocation of its own, which shares the tables of this one.
    ///
    /// The content interpreter tells the profile `DeviceCMYK` is read through — an output intent's,
    /// a group's — from the same profile named by an `ICCBased` space, whose colours no group
    /// redefines (ISO 32000-2 §11.7.2), and it tells them apart by their allocations. So a profile
    /// read once for several uses is handed to each as its own.
    #[must_use]
    pub fn of_its_own(self: &Arc<Self>) -> Arc<Self> {
        Arc::new(Self::clone(self))
    }

    /// Where the tables this profile shares with its clones are held: equal for two profiles that
    /// were read once between them, and no other profile's while either stands.
    #[must_use]
    pub fn tables_at(&self) -> usize {
        Arc::as_ptr(&self.colorimetric).addr()
    }

    /// The bytes [`Profile::with_source`] kept, if any.
    #[must_use]
    pub fn source(&self) -> Option<&Arc<[u8]>> {
        self.source.as_ref()
    }

    /// Each component's range, in order: [`Profile::component_range`] for every channel.
    pub fn ranges(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        (0..self.channels).map(|component| self.component_range(component))
    }

    /// How many components a colour in this profile's space has.
    #[must_use]
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// The same profile, with ISO 32000-2 §8.6.5.5 Table 65's `/Range` in place of the range
    /// the profile's own data colour space states.
    ///
    /// > These values shall match the information in the ICC profile.
    ///
    /// So a document that states one is restating what `Profile::range` already holds, and
    /// the two agree for every conformant file. Where they do not, the file's is taken: Table
    /// 65 makes `/Range` the statement "of the minimum and maximum valid values of the
    /// corresponding colour components", and §8.4.1 makes those bounds the ones the current
    /// colour is held to — "\[p]arameters that are numeric values, such as the current colour,
    /// line width, and miter limit, shall be clipped into valid range, if necessary".
    ///
    /// `range` is Table 65's array read in pairs. One of the wrong length is not this clause's
    /// range at all and is ignored, as is a pair whose minimum exceeds its maximum: both leave
    /// the profile stating what it stated, which is the entry's own default.
    #[must_use]
    pub fn with_range(mut self, range: &[(f32, f32)]) -> Self {
        if range.len() != self.channels {
            return self;
        }
        let mut stated = self.range;
        for (slot, (low, high)) in stated.iter_mut().zip(range.iter().copied()) {
            if low.is_finite() && high.is_finite() && low <= high {
                *slot = (low, high);
            }
        }
        if stated != self.range {
            // Two `ICCBased` spaces over one profile stating different ranges are two spaces,
            // and [`Profile::identity`] is what the press registry and §8.6.5.7's passthrough
            // tell spaces apart by. A conformant file cannot produce the case — the sentence
            // above says both must match the profile — so this only has to keep a malformed
            // one from being read as a press it is not.
            let mut hash = 0xcbf2_9ce4_8422_2325_u64;
            for (low, high) in stated {
                for byte in low
                    .to_bits()
                    .to_be_bytes()
                    .into_iter()
                    .chain(high.to_bits().to_be_bytes())
                {
                    hash ^= u64::from(byte);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
            self.identity ^= u128::from(hash);
            self.range = stated;
            // ISO/CD 18619 (2013) section 4.2.2.2's vertex set is stated in device values, so
            // a range that moved moves the black point found at its ends. Clearing the cell
            // is how a `OnceLock` is reset: the next caller computes it over the new range.
            Arc::make_mut(&mut self.colorimetric).black = OnceLock::new();
        }
        self
    }

    /// The device components a unit-interval colour stands for: [`Profile::encoded`] undone.
    ///
    /// What the "from CIE" direction produces is a table's or a curve's output, which is on the
    /// unit interval whatever the space's own components run over, and §8.6.5.5's range is what
    /// says which numbers those are. The identity for the three data colour spaces whose range
    /// is the unit interval.
    fn decoded(&self, mut values: [f32; MAX_OUTPUTS]) -> [f32; MAX_OUTPUTS] {
        for (index, value) in values.iter_mut().enumerate().take(self.channels) {
            let (low, high) = self.range.get(index).copied().unwrap_or((0.0, 1.0));
            *value = low + *value * (high - low);
        }
        values
    }

    /// The valid range of one of this profile's components, as §8.6.5.5 states it.
    ///
    /// Table 68's row for the profile's own data colour space, or Table 65's `/Range` where the
    /// document restated it. A component past this profile's own is the unit interval, which is
    /// what every device space's is.
    #[must_use]
    pub fn component_range(&self, component: usize) -> (f32, f32) {
        self.range.get(component).copied().unwrap_or((0.0, 1.0))
    }

    /// A colour in this profile's own components, on the unit interval its tables index by.
    ///
    /// Two clauses in one function, and neither of them is the ICC's. §8.4.1 clips the current
    /// colour "into valid range", and [`Profile::range`] is what §8.6.5.5 says that range is;
    /// the division then puts the clipped value where a lookup table, a tone curve or a
    /// colourant matrix can be indexed by it. For the three data colour spaces whose range is
    /// the unit interval the whole of it is `clamp(0.0, 1.0)`, which is what every curve in
    /// here already did to its own input — so nothing but a `'Lab '` profile sees a different
    /// number because of this.
    fn encoded(&self, values: &[f32]) -> [f32; MAX_OUTPUTS] {
        let mut out = [0.0f32; MAX_OUTPUTS];
        for (index, slot) in out.iter_mut().enumerate().take(self.channels) {
            let (low, high) = self.range.get(index).copied().unwrap_or((0.0, 1.0));
            let value = values.get(index).copied().unwrap_or(low).clamp(low, high);
            let span = high - low;
            // A degenerate range states one value, and that value is where the table starts.
            *slot = if span > 0.0 {
                (value - low) / span
            } else {
                0.0
            };
        }
        out
    }

    /// What tells this profile's bytes apart from another's.
    ///
    /// Two profiles parsed from the same bytes have the same identity, and that is the whole
    /// contract: `crate::colour`'s press registry uses it to recognise a profile it has
    /// already sampled, and §8.6.5.7's implicit conversion uses it to recognise the space a
    /// colour is already *in* — "in the case of 4 component colour spaces avoids the
    /// conversion from 4 components to 3 and back to 4, a process that loses critical colour
    /// information".
    ///
    /// It is the profile's length beside a 64-bit FNV-1a of its bytes rather than a
    /// cryptographic digest, because what it has to survive is a document's own profiles being
    /// distinguished from each other, not an adversary constructing a pair. Two *different*
    /// profiles of the same length whose hashes also collide would be treated as one press;
    /// at 2⁻⁶⁴ per pair and a handful of profiles per document, that is a stated bound rather
    /// than an assumed impossibility.
    #[must_use]
    pub fn identity(&self) -> u128 {
        self.identity
    }

    /// The heap bytes this profile can hold, under any intent: the samples and curves of its
    /// colorimetric transform and of its "from CIE" table, and for each of the perceptual and
    /// saturation tables the tag's own copy of the bytes and the largest table those bytes can
    /// parse into.
    ///
    /// What a [`crate::colour::Presses`] charges beside a press's grids for the profile the press
    /// keeps to convert *in* (ISO 32000-2 §8.6.5.5). A clone of a profile shares its tables with
    /// the profile it was cloned from, which a press outlives, so all of it is the press's. The alternate tables are parsed on first use,
    /// and the charge is made before that: a tag's byte holds one sample at most, a sample parses
    /// into one `f32`, so the parsed table is at most `PARSED_BYTES_PER_TAG_BYTE` times the tag
    /// and the tag's bytes stay. A function of the profile alone, so that the refusal does not
    /// depend on which intent drew first; an estimate of the allocation, not the allocator's
    /// figure.
    #[must_use]
    pub fn owned_bytes(&self) -> usize {
        let transform = match &self.colorimetric.transform {
            Transform::Lut(lut) => lut.owned_bytes(),
            Transform::Matrix { curves, .. } => curves_bytes(curves),
            Transform::Grey(curve) => curve.owned_bytes(),
        };
        let inverse = self.inverse.as_ref().map_or(0, |lut| lut.owned_bytes());
        let own_inverse = [&self.perceptual_inverse, &self.saturation_inverse]
            .into_iter()
            .map(|own| match own {
                IntentInverse::Inverse => 0,
                IntentInverse::Own { tag, .. } => tag_and_parse_bytes(tag),
            })
            .fold(0usize, usize::saturating_add);
        transform
            .saturating_add(inverse)
            .saturating_add(own_inverse)
            .saturating_add(self.perceptual.owned_bytes())
            .saturating_add(self.saturation.owned_bytes())
    }

    /// [`Self::owned_bytes`] and the bytes the profile was read from, where it keeps them
    /// ([`Self::with_source`]): what a memo that keeps the profile keeps alive.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.owned_bytes()
            .saturating_add(self.source().map_or(0, |source| source.len()))
    }

    /// Converts a colour in this profile's space to sRGB, with black point compensation.
    #[must_use]
    pub fn to_rgb(&self, values: &[f32]) -> Color {
        self.to_rgb_with(values, Rendering::compensating())
    }

    /// Converts a colour under the intent and black point `rendering` states.
    ///
    /// A colour that reaches the connection space through a grey curve is written as the grey
    /// ICC.1:2022 Annex F.2 makes it ([`Self::answers_grey`], ADR 7021).
    #[must_use]
    pub fn to_rgb_with(&self, values: &[f32], rendering: Rendering) -> Color {
        let xyz = self.to_xyz_with(values, rendering);
        if self.answers_grey(rendering) {
            crate::colour::achromatic_xyz_d50_to_srgb(xyz)
        } else {
            crate::colour::xyz_d50_to_srgb(xyz)
        }
    }

    /// Whether every colour of this profile under `rendering` is a grey by the profile's own
    /// construction: the route `rendering`'s intent takes is a grey curve with no `A2B` table
    /// (ICC.1:2022 Annex F.2, in which the curve's value multiplies the connection space's
    /// white), under any intent but the absolute colorimetric one.
    ///
    /// A one-component profile whose route is a lookup table is not asked: its outputs are the
    /// table's to state, and they may state a tint. Nor is the absolute intent, under which
    /// clause 6.3.2.2's Equations (4) to (6) multiply each channel by the media white point's
    /// own ratio, so a profile whose `wtpt` is a tinted paper answers that paper, which is the
    /// intent's whole purpose (ADR 7021).
    #[must_use]
    pub fn answers_grey(&self, rendering: Rendering) -> bool {
        rendering.transform() != A2b::Absolute
            && matches!(
                self.route(rendering.transform()).transform,
                Transform::Grey(_)
            )
    }

    /// The D50 XYZ a colour in this profile's space becomes, under `rendering`.
    ///
    /// What [`Self::to_rgb_with`] hands the one matrix that turns an XYZ into a pixel, and
    /// what a caller converting *between* CIE-based spaces wants before that matrix — a
    /// colour going into another profile's [`Self::to_device`] has no business passing
    /// through sRGB's gamut on the way.
    #[must_use]
    pub fn to_xyz_with(&self, values: &[f32], rendering: Rendering) -> [f32; 3] {
        let route = self.route(rendering.transform());
        let mut xyz = self.connection(&route.transform, &self.encoded(values));

        // The absolute colorimetric intent: ICC.1:2022 clause 6.3.2.2's Equations (4) to (6),
        // each media-relative tristimulus value multiplied by the ratio of the media white
        // point to the connection space's white. A table states media-relative colorimetry —
        // the medium's own white lands on the connection space's — and this is what puts the
        // paper back: under Table 69's `AbsoluteColorimetric` "no correction shall be made for
        // the output medium's white point (such as the colour of unprinted paper)". The screen
        // this converts for is a display, whose media white point clause 9.2.36 fixes at the
        // connection space's, so the destination's side of the ratio is one and the source's
        // is the whole of it.
        if rendering.transform() == A2b::Absolute {
            for ((value, white), medium) in xyz.iter_mut().zip(WHITE).zip(self.media_white) {
                *value *= medium / white;
            }
        }

        // Black point compensation, ISO/CD 18619 (2013) section 4.2.7: the source's darkest
        // colour is brought onto the destination's instead of onto a dark grey, by the one
        // scale and offset section 4.2.6 computes from the two black points. It is applied
        // here because section 4.2.7 puts it here — between the source profile's output and
        // the destination profile's input, both in PCSXYZ.
        if let Some(black) = self.black_of(route).filter(|_| rendering.black_point()) {
            let (scale, offset) = compensation(black);
            for (value, shift) in xyz.iter_mut().zip(offset) {
                *value = scale.mul_add(*value, shift);
            }
        }
        xyz
    }

    /// Whether the profile's data colour space is `'Lab '`: ISO 32000-2 §11.6.6's
    /// "lightness-chromaticity" `ICCBased` space, which is no blending colour space.
    pub(crate) fn is_lab_data(&self) -> bool {
        self.lab_data
    }

    /// Whether this profile carries the "from CIE" information §8.6.5.5 asks of a blending
    /// colour space — a `B2A1` or `B2A0` table this crate can evaluate, or the matrix and
    /// tone curves of a three-component display profile, which are their own inverse.
    ///
    /// §11.3.4 says what the word means: "the ICC profile shall be capable of both device to
    /// PCS and PCS to device transformations". A matrix profile states no `B2A` table because
    /// it needs none — its 3×3 matrix inverts and its tone curves are monotone, and ISO
    /// 15076-1 defines the PCS-to-device direction of such a profile as exactly that inverse
    /// — so it is capable of both and this answers so.
    #[must_use]
    pub fn is_bidirectional(&self) -> bool {
        self.inverse.is_some() || matches!(self.colorimetric.transform, Transform::Matrix { .. })
    }

    /// The two stages of a three-component matrix profile, or `None` for any other shape.
    ///
    /// What a caller sampling the conversion *out* wants apart: the tone curves are one
    /// function per component and the matrix is linear, so the two can be carried as curves
    /// and corners rather than as one grid over the whole conversion — `pdf_render::ColourCube`
    /// is built that way, and `crate::colour` says why the separation matters.
    #[must_use]
    pub fn matrix_stages(&self) -> Option<MatrixStages<'_>> {
        match &self.colorimetric.transform {
            Transform::Matrix { curves, columns } => Some(MatrixStages { curves, columns }),
            Transform::Lut(_) | Transform::Grey(_) => None,
        }
    }

    /// The device colour that reproduces a D50 XYZ, through the profile's `B2A` table.
    ///
    /// This is the conversion *into* an `ICCBased` blending colour space — the destination
    /// half of §8.6.5.5's sentence quoted in the module header — and it is the profile's
    /// own answer rather than a search over its `A2B`: ISO 32000-2 §10.3.1 hands a
    /// CIE-to-CIE conversion to the ICC specification, and a `B2A` table is that
    /// specification's statement of which device colour a connection-space colour becomes,
    /// gamut mapping included. Where the colour lies outside the device's gamut the table's
    /// answer is the profile writer's mapping, which is what §11.7.5.3 means by the rendering
    /// intent "taking into account the target space's colour gamut".
    ///
    /// `rendering` says what `xyz` was produced *under* by [`Self::to_xyz_with`], so that the
    /// two directions are inverses in the same sense: its black point compensation is undone
    /// first, and so is [`A2b::Absolute`]'s media white — ICC.1:2022 clause 6.3.2.2's
    /// Equations (1) to (3), the reciprocal ratio, applied to *this* profile's white since a
    /// colour entering a press is relative to the press's paper — so that a colour taken out
    /// of the press and brought back in lands on the device colour it came from, to the
    /// profile's own round-trip precision. Its intent also selects the table, which is
    /// `Profile::inverse_for`'s: the intent of the *object* being converted, which §11.7.5.3 makes
    /// "the rendering intent parameter associated with the object" (ADR 2757).
    ///
    /// The result has the profile's channel count and zeros beyond it. `None` where the
    /// profile carries no table this crate reads, which [`Self::is_bidirectional`] says in
    /// advance.
    #[must_use]
    pub fn to_device(&self, xyz: [f32; 3], rendering: Rendering) -> Option<[f32; MAX_OUTPUTS]> {
        // A matrix profile's conversion in is its own two stages run backwards — ISO 15076-1
        // states the PCS-to-device direction of a three-component matrix profile as the
        // inverse of the matrix followed by the inverse of each tone curve — after what
        // `rendering` asked of the conversion out is undone, which [`Self::matrix_light`] does. A
        // colour the device cannot reach is clamped to its range per component after the
        // matrix, which is the clamp §8.6.5.3 applies to a component "falling outside that
        // range" and the only answer the two stages define.
        if matches!(&self.colorimetric.transform, Transform::Matrix { .. }) {
            let linear = self.matrix_light(xyz, rendering)?;
            let mut out = [0.0f32; MAX_OUTPUTS];
            for (channel, value) in out.iter_mut().enumerate().take(3) {
                *value = self.matrix_component(channel, linear[channel]);
            }
            return Some(out);
        }
        let inverse = self.inverse_for(rendering.transform())?;
        let xyz = self.as_the_table_stated(xyz, rendering);
        let pcs = if self.lab_pcs {
            crate::colour::xyz_to_lab(xyz)
        } else {
            xyz
        };
        let mut out = inverse.apply(&inverse.encoding.encode(pcs), 3);
        for value in out.iter_mut().skip(self.channels) {
            *value = 0.0;
        }
        Some(self.decoded(out))
    }

    /// The connection-space colour the selected transform gave before [`Self::to_xyz_with`]
    /// applied what `rendering` asks: the media white and the black point compensation undone.
    ///
    /// The two never meet: §8.6.5.9 turns the compensation off under the absolute intent, which
    /// [`Rendering::new`] holds. The compensation is ISO/CD 18619 (2013) section 4.2.7's map run
    /// backwards, on the route the colour was produced *under* rather than on the colorimetric
    /// one: this is a round trip and not a second compensation.
    fn as_the_table_stated(&self, mut xyz: [f32; 3], rendering: Rendering) -> [f32; 3] {
        if rendering.transform() == A2b::Absolute {
            for ((value, white), medium) in xyz.iter_mut().zip(WHITE).zip(self.media_white) {
                // Positive by construction — `parse` keeps no media white with a zero axis.
                *value *= white / medium;
            }
        }
        if let Some(black) = self
            .black_of(self.route(rendering.transform()))
            .filter(|_| rendering.black_point())
        {
            let (scale, offset) = compensation(black);
            for (value, shift) in xyz.iter_mut().zip(offset) {
                *value = (*value - shift) / scale;
            }
        }
        xyz
    }

    /// The linear values a matrix profile's inverse matrix gives a D50 XYZ, before the tone
    /// curves and without their clamp.
    ///
    /// [`Self::to_device`]'s first stage for such a profile, by itself, so that a caller
    /// carrying the conversion in as separate stages has the linear one alone — which is what
    /// `crate::colour`'s cube into a blending colour space is built from. Unclamped for that
    /// caller's sake: it interpolates this map between its corners, and the clamp belongs
    /// after the interpolation, where [`Self::matrix_component`] applies it.
    ///
    /// `None` for any profile that is not a three-component matrix profile, and for one whose
    /// matrix will not invert.
    #[must_use]
    pub fn matrix_light(&self, xyz: [f32; 3], rendering: Rendering) -> Option<[f32; 3]> {
        let Transform::Matrix { columns, .. } = &self.colorimetric.transform else {
            return None;
        };
        crate::colour::solve_three(columns, self.as_the_table_stated(xyz, rendering))
    }

    /// The device value on `channel` whose light a matrix profile's tone curve makes `light`.
    ///
    /// [`Self::to_device`]'s second stage for such a profile: the curve inverted, with the
    /// clamp ISO 32000-2 §8.6.5.3 applies to a component "falling outside that range" — the
    /// only answer the two stages define for a colour the device cannot reach — and
    /// `Self::decoded`'s map onto this component's own range. A channel the profile states
    /// no curve for is zero, which is what zipping the curves with the outputs already gave
    /// it.
    #[must_use]
    pub fn matrix_component(&self, channel: usize, light: f32) -> f32 {
        let Transform::Matrix { curves, .. } = &self.colorimetric.transform else {
            return 0.0;
        };
        let value = curves
            .get(channel)
            .map_or(0.0, |curve| curve.invert(light.clamp(0.0, 1.0)));
        let (low, high) = if channel < self.channels {
            self.component_range(channel)
        } else {
            (0.0, 1.0)
        };
        low + value * (high - low)
    }
}

/// Largest number of output channels a table is evaluated for.
///
/// Four: PDF's `/N` permits one, three or four, and a table with more outputs — ICC permits
/// fifteen — has the rest unread, which costs nothing this crate could consume.
pub const MAX_OUTPUTS: usize = 4;

/// The component range of every data colour space but one: ISO 32000-2 §8.6.5.5 Table 68's
/// `[0.0 1.0]` for `Gray`, `RGB` and `CMYK`, which is also Table 65's default for `/Range`.
const UNIT_RANGE: [(f32, f32); MAX_OUTPUTS] = [(0.0, 1.0); MAX_OUTPUTS];

/// Table 68's component range for an ICC `L*a*b*` data colour space: "𝐿 ∗ : [0 100] ; a ∗ and
/// 𝑏 ∗ : [-128 127]".
///
/// The fourth pair is unread — a `'Lab '` profile has three components — and is the unit
/// interval so that the constant is a whole range whatever is asked of it.
const LAB_RANGE: [(f32, f32); MAX_OUTPUTS] =
    [(0.0, 100.0), (-128.0, 127.0), (-128.0, 127.0), (0.0, 1.0)];

/// A three-component matrix profile's conversion to the connection space, in its two stages.
///
/// See [`Profile::matrix_stages`].
#[derive(Debug, Clone, Copy)]
pub struct MatrixStages<'a> {
    curves: &'a [Curve],
    columns: &'a [[f32; 3]; 3],
}

impl MatrixStages<'_> {
    /// The tone curve of `channel` at the device value `value`: the profile's light on that
    /// axis, before the matrix.
    #[must_use]
    pub fn linear(&self, channel: usize, value: f32) -> f32 {
        self.curves
            .get(channel)
            .map_or(value.clamp(0.0, 1.0), |curve| curve.apply(value))
    }

    /// The connection-space XYZ of three linear values: the matrix, one column per channel.
    #[must_use]
    pub fn xyz(&self, linear: [f32; 3]) -> [f32; 3] {
        let mut xyz = [0.0f32; 3];
        for (column, light) in self.columns.iter().zip(linear) {
            for (axis, out) in xyz.iter_mut().enumerate() {
                *out += light * column.get(axis).copied().unwrap_or(0.0);
            }
        }
        xyz
    }
}

/// Largest number of input channels a table is evaluated for without allocating.
///
/// ICC permits fifteen; PDF's `/N` permits one, three or four. The bound is the format's
/// rather than PDF's so that a profile outside PDF's range is still evaluated, and it is a
/// bound rather than a `Vec` because this runs **once per pixel** of an image in an
/// `ICCBased` space. The five `Vec`s the first version allocated per call cost 900
/// instructions a pixel, which is 3.1 G on one 2500x1364 photograph — twenty times the rest
/// of that page put together.
const MAX_INPUTS: usize = 15;

impl Lut {
    /// Runs a colour through the input curves, the table and the output curves.
    ///
    /// The output holds [`MAX_OUTPUTS`] components, of which a "to CIE" table fills three —
    /// the connection space has three, and [`Encoding::decode`] reads exactly that many — and
    /// a "from CIE" table fills the device's count.
    fn apply(&self, values: &[f32], channels: usize) -> [f32; MAX_OUTPUTS] {
        let count = channels.min(MAX_INPUTS);
        let mut inputs = [0.0f32; MAX_INPUTS];
        for (index, slot) in inputs.iter_mut().enumerate().take(count) {
            *slot = values.get(index).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        }

        // A `mft` table's matrix applies only to an XYZ input space, which for a "to CIE"
        // table a PDF never has; it is read and applied anyway so that a profile carrying one
        // is not silently ignored. For a "from CIE" table the input *is* the connection
        // space, and the parser drops the matrix where that space is Lab.
        if let Some(matrix) = &self.matrix
            && count == 3
        {
            let mut out = [0.0f32; 3];
            for (row, value) in out.iter_mut().enumerate() {
                for (column, input) in inputs.iter().enumerate().take(3) {
                    *value += matrix
                        .get(row.saturating_mul(3).saturating_add(column))
                        .copied()
                        .unwrap_or(0.0)
                        * input;
                }
            }
            for (slot, value) in inputs.iter_mut().zip(out) {
                *slot = value;
            }
        }

        for (index, value) in inputs.iter_mut().enumerate().take(count) {
            if let Some(curve) = self.input.get(index) {
                *value = curve.apply(*value);
            }
        }

        // A `mBA ` tag's matrix and M curves, between the B curves and the table
        // (ICC.1:2022 clause 10.13.1).
        if let Some(offsets) = &self.offsets
            && count == 3
        {
            affine(offsets, &mut inputs);
        }
        for (index, value) in inputs.iter_mut().enumerate().take(count) {
            if let Some(curve) = self.mid.get(index) {
                *value = curve.apply(*value);
            }
        }

        let mut out = self.sample(inputs.get(..count).unwrap_or_default());

        // A `mAB ` tag's M curves and matrix, between the table and the B curves (clause
        // 10.12.1). The parser keeps a matrix only over three outputs, as clause 10.12.5's
        // three rows require.
        for (index, value) in out.iter_mut().enumerate() {
            if let Some(curve) = self.post_curves.get(index) {
                *value = curve.apply(*value);
            }
        }
        if let Some(matrix) = &self.post_matrix
            && self.outputs == 3
        {
            affine(matrix, &mut out);
        }

        for (index, value) in out.iter_mut().enumerate() {
            if let Some(curve) = self.output.get(index) {
                *value = curve.apply(*value);
            }
        }
        out
    }

    /// Samples the table, interpolating multilinearly between grid points.
    ///
    /// A table with no grid is a v4 tag that states no CLUT, which its parser admits only where
    /// the input and output counts are equal (ICC.1:2022 clauses 10.12.3 and 10.13.5): the
    /// stage is not performed, and each input is the output of the same index.
    fn sample(&self, inputs: &[f32]) -> [f32; MAX_OUTPUTS] {
        let dimensions = self.grid.len();
        let mut result = [0.0f32; MAX_OUTPUTS];
        if dimensions == 0 {
            for (slot, input) in result.iter_mut().zip(inputs).take(self.outputs) {
                *slot = *input;
            }
            return result;
        }
        if dimensions > MAX_INPUTS {
            return result;
        }
        let mut base = [0usize; MAX_INPUTS];
        let mut fraction = [0.0f32; MAX_INPUTS];
        for (index, points) in self.grid.iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "grid sizes are bounded by MAX_CLUT"
            )]
            let last = points.saturating_sub(1) as f32;
            let position = (inputs.get(index).copied().unwrap_or(0.0) * last).clamp(0.0, last);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "position is clamped to 0..=last"
            )]
            let floor = position.floor() as usize;
            if let Some(slot) = base.get_mut(index) {
                *slot = floor.min(points.saturating_sub(1));
            }
            if let Some(slot) = fraction.get_mut(index) {
                *slot = position - position.floor();
            }
        }

        let Some(corners) = 1usize.checked_shl(u32::try_from(dimensions).unwrap_or(32)) else {
            return result;
        };

        for corner in 0..corners {
            let mut weight = 1.0f32;
            let mut offset = 0usize;
            for (dimension, points) in self.grid.iter().enumerate() {
                let up = corner
                    .checked_shr(u32::try_from(dimension).unwrap_or(0))
                    .unwrap_or(0)
                    & 1;
                let f = fraction.get(dimension).copied().unwrap_or(0.0);
                weight *= if up == 1 { f } else { 1.0 - f };
                let index = base
                    .get(dimension)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(up)
                    .min(points.saturating_sub(1));
                // The *last* input varies fastest in an ICC table, which is the opposite
                // of a PDF sampled function. Reading it the other way round produces a
                // colour that is smooth, plausible and wrong.
                offset = offset.saturating_mul(*points).saturating_add(index);
            }
            if weight == 0.0 {
                continue;
            }
            for (component, value) in result.iter_mut().enumerate().take(self.outputs) {
                let at = offset
                    .saturating_mul(self.outputs)
                    .saturating_add(component);
                *value += weight * self.samples.get(at).copied().unwrap_or(0.0);
            }
        }
        result
    }
}

/// A v4 tag's matrix stage over the first three of `values`: ICC.1:2022 clause 10.12.5's
/// Equation (17), `Y1 = e1·X1 + e2·X2 + e3·X3 + e10` and its two siblings, which clause 10.13.3
/// restates for `mBA `. `matrix` holds `e1` to `e9` row by row and then the offsets `e10` to
/// `e12`; each result is clipped to 0 to 1, as both clauses require of it.
fn affine(matrix: &[f32; 12], values: &mut [f32]) {
    let mut out = [0.0f32; 3];
    for (row, value) in out.iter_mut().enumerate() {
        for (column, input) in values.iter().enumerate().take(3) {
            *value += matrix
                .get(row.saturating_mul(3).saturating_add(column))
                .copied()
                .unwrap_or(0.0)
                * input;
        }
        *value += matrix
            .get(9usize.saturating_add(row))
            .copied()
            .unwrap_or(0.0);
    }
    for (slot, value) in values.iter_mut().zip(out) {
        *slot = value.clamp(0.0, 1.0);
    }
}

/// Whether a profile header's PCS illuminant field (bytes 68 to 79) is D50: an `XYZNumber`
/// whose three values, rounded to four decimals, are 0.9642, 1.0 and 0.8249 — the test
/// ICC.1:2022 clause 7.2.16 and ICC.2:2023 clause 7.2.18 state for it.
fn states_d50(data: &[u8]) -> bool {
    [68usize, 72, 76].into_iter().zip(WHITE).all(|(at, white)| {
        // Each of D50's values has four decimals, so rounding to four decimals lands on it
        // exactly where the value is within half a unit of the fourth.
        fixed_at(data, at).is_some_and(|value| (value - white).abs() < 0.000_05)
    })
}

/// The signature, the offset and the length of each tag the profile's table lists, in its order
/// (ICC.1:2022 clause 7.3), or `None` where the table does not lie inside the data or, with the
/// bound in `over`, lists more tags than this reader reads.
fn tag_directory<'a>(
    data: &'a [u8],
    over: &mut Option<Overrun>,
) -> Option<Vec<(&'a [u8], usize, usize)>> {
    // not a repair: a number no memory can hold lies outside the profile, and is refused as one.
    let number = |at: usize| usize::try_from(u32_at(data, at)?).ok();
    let count = number(128)?;
    if count > MAX_TAGS {
        return reached(over, &ICC_TAGS, count, MAX_TAGS);
    }
    let mut tags = Vec::with_capacity(count);
    for index in 0..count {
        let at = 132usize.checked_add(index.checked_mul(12)?)?;
        let signature = data.get(at..at.checked_add(4)?)?;
        let offset = number(at.checked_add(4)?)?;
        let length = number(at.checked_add(8)?)?;
        tags.push((signature, offset, length));
    }
    Some(tags)
}

/// Whether a profile's header states a major version past ICC.1's fourth, which is the last one
/// ISO 32000-2 §8.6.5.5's Table 66 names: ICC.2's, whose profiles this reader reads only so far
/// as they are written as a fourth-version one is. Bytes without the signature every header carries
/// are no profile, of any version.
fn states_a_later_version(data: &[u8]) -> bool {
    data.get(36..40) == Some(b"acsp") && data.get(8).is_some_and(|major| *major >= 5)
}

/// The matrix-and-curve transform of an `'RGB '` profile: its three tone curves and its three
/// colourants, or `None` where one of the six is absent or does not read (ADR 10420).
fn matrix_of_tags<'t>(
    find: impl Fn(&[u8]) -> Option<&'t [u8]>,
    over: &mut Option<Overrun>,
) -> Option<Transform> {
    let curves = [b"rTRC", b"gTRC", b"bTRC"]
        .into_iter()
        .map(|name| parse_curve(find(name)?, over))
        .collect::<Option<Vec<_>>>()?;
    let column = |name: &[u8]| -> Option<[f32; 3]> {
        let tag = find(name)?;
        Some([fixed_at(tag, 8)?, fixed_at(tag, 12)?, fixed_at(tag, 16)?])
    };
    let columns = [column(b"rXYZ")?, column(b"gXYZ")?, column(b"bXYZ")?];
    Some(Transform::Matrix { curves, columns })
}

/// What a glance at a lookup table's stated sizes says of its body.
enum Body {
    /// The tag holds every value it states.
    Whole,
    /// It does not, or states a size no table has.
    Unread,
    /// It states more than a bound of this reader's: the bound, what is stated, what is admitted.
    Past(&'static BoundClass, usize, usize),
}

/// What there is to say of each table the profile states for another intent, or into its own space:
/// one that does not run between the profile's components and the connection space
/// ([`states_a_table`]), lies outside the profile, or does not hold what it states ([`body_of`]) is
/// passed over.
///
/// Asked while the profile is read and not where a table is parsed, which is at the first colour
/// that asks for its intent and far from the document.
fn tables_beside_the_first<'t>(
    locate: impl Fn(&[u8]) -> Option<(usize, usize)>,
    slice: impl Fn((usize, usize)) -> Option<&'t [u8]>,
    channels: usize,
) -> impl Iterator<Item = Body> {
    [
        (b"A2B0", false),
        (b"A2B2", false),
        (b"B2A0", true),
        (b"B2A1", true),
        (b"B2A2", true),
    ]
    .into_iter()
    .filter_map(move |(name, from_pcs)| {
        let tag = slice(locate(name)?).filter(|tag| states_a_table(tag, from_pcs, channels));
        Some(tag.map_or(Body::Unread, body_of))
    })
}

/// Whether the tag of a lookup table holds what its own header states, by arithmetic on the sizes
/// it states and with no value read: [`parse_lut`]'s refusals, at the cost of a few bytes looked at.
fn body_of(tag: &[u8]) -> Body {
    let four = tag.get(..4);
    let body = match four {
        Some(b"mft1") => body_of_mft(tag, 1),
        Some(b"mft2") => body_of_mft(tag, 2),
        _ => body_of_v4(tag, four == Some(b"mBA ")),
    };
    // not a repair: the table is passed over, and `parse_reporting` says so by its class.
    body.unwrap_or(Body::Unread)
}

/// [`body_of`] for the `lut8Type` and `lut16Type` tags (ICC.1:2022 clauses 10.10 and 10.11):
/// input tables, then the lookup table, then output tables, with nothing between.
fn body_of_mft(tag: &[u8], width: usize) -> Option<Body> {
    let [inputs, outputs, points] = [8, 9, 10].map(|at| tag.get(at).map(|n| usize::from(*n)));
    let (inputs, outputs, points) = (inputs?, outputs?, points?);
    let (first, last, start) = if width == 1 {
        (256, 256, 48)
    } else {
        (
            usize::from(u16_at(tag, 48)?),
            usize::from(u16_at(tag, 50)?),
            52,
        )
    };
    if points < 2 || first < 2 || last < 2 {
        return Some(Body::Unread);
    }
    // not a repair: a count of one byte, which always fits.
    let inputs_power = u32::try_from(inputs).ok()?;
    let total = points.checked_pow(inputs_power)?.checked_mul(outputs)?;
    if total > MAX_CLUT {
        return Some(Body::Past(&ICC_CLUT_ENTRIES, total, MAX_CLUT));
    }
    let count = inputs
        .checked_mul(first)?
        .checked_add(total)?
        .checked_add(outputs.checked_mul(last)?)?;
    holds(tag, start, count, width).map(|()| Body::Whole)
}

/// [`body_of`] for the version 4 tags (ICC.1:2022 clauses 10.12 and 10.13), whose five elements lie
/// where five offsets say. `from_pcs` is the direction, which says how many channels each set of
/// curves has.
fn body_of_v4(tag: &[u8], from_pcs: bool) -> Option<Body> {
    let [inputs, outputs] = [8, 9].map(|at| tag.get(at).map(|n| usize::from(*n)));
    let (inputs, outputs) = (inputs?, outputs?);
    // not a repair: an offset no memory can hold lies outside the tag, and is refused as one.
    let offset = |at: usize| usize::try_from(u32_at(tag, at)?).ok();
    let (b_at, matrix_at, m_at, clut_at, a_at) = (
        offset(12)?,
        offset(16)?,
        offset(20)?,
        offset(24)?,
        offset(28)?,
    );
    if matrix_at != 0 {
        holds(tag, matrix_at, 12, 4)?;
    }
    if clut_at == 0 {
        if inputs != outputs {
            return Some(Body::Unread);
        }
    } else {
        let width = usize::from(*tag.get(clut_at.checked_add(16)?)?);
        let grid = tag.get(clut_at..clut_at.checked_add(inputs)?)?;
        if !(1..=2).contains(&width) || grid.iter().any(|points| *points < 2) {
            return Some(Body::Unread);
        }
        let total = grid
            .iter()
            .try_fold(outputs, |all, points| all.checked_mul(usize::from(*points)))?;
        if total > MAX_CLUT {
            return Some(Body::Past(&ICC_CLUT_ENTRIES, total, MAX_CLUT));
        }
        holds(tag, clut_at.checked_add(20)?, total, width)?;
    }
    // The B curves are on the connection space's side and the A curves on the device's; the M
    // curves are beside the matrix, on the connection space's.
    let (device, connection) = if from_pcs {
        (outputs, inputs)
    } else {
        (inputs, outputs)
    };
    for (start, count) in [(b_at, connection), (m_at, connection), (a_at, device)] {
        let mut at = start;
        for _ in 0..if start == 0 { 0 } else { count } {
            let curve = tag.get(at..)?;
            // not a repair: a count no memory can hold runs past the tag, and is refused as one.
            let points = usize::try_from(u32_at(curve, 8)?).ok()?;
            if curve.get(..4)? == b"curv" && points > MAX_CURVE_POINTS {
                return Some(Body::Past(&ICC_CURVE_POINTS, points, MAX_CURVE_POINTS));
            }
            let length = curve_length(curve)?;
            holds(curve, 0, length, 1)?;
            at = at.checked_add(length)?;
            at = at.checked_add(at.wrapping_neg() % 4)?;
        }
    }
    Some(Body::Whole)
}

/// Whether a table's own header states a lookup table of the direction asked for, between
/// `channels` components and the connection space's three.
///
/// ICC.1:2022 gives a table one input channel per component of the space it runs from and one
/// output channel per component of the space it runs to (clauses 10.10 to 10.13, Table 41), at
/// bytes 8 and 9 of every one of the four types.
fn states_a_table(tag: &[u8], from_pcs: bool, channels: usize) -> bool {
    let typed = match tag.get(..4) {
        Some(b"mft1" | b"mft2") => true,
        Some(b"mAB ") => !from_pcs,
        Some(b"mBA ") => from_pcs,
        _ => false,
    };
    let (inputs, outputs) = if from_pcs {
        (3, channels)
    } else {
        (channels, 3)
    };
    let states = |at: usize, count: usize| tag.get(at).is_some_and(|n| usize::from(*n) == count);
    typed && states(8, inputs) && states(9, outputs)
}

/// The D50 white point, which is the connection space's own.
const WHITE: [f32; 3] = crate::colour::D50;

/// The three "from CIE" tables [`Profile::parse`] keeps apart, by the tags `locate` finds and
/// `slice` cuts out of the profile.
///
/// The first is ranked as the "to CIE" one is: `B2A1` is relative colorimetric, which is PDF's
/// default rendering intent, and `B2A0` is the fallback. The other two are `B2A0` and `B2A2`, each
/// kept as bytes where it is a tag the first did not take, for `Profile::inverse_for` (ADR 2757).
/// A table this cannot read costs the profile nothing it had — the conversion out is the
/// profile's whatever the conversion in is — so a refusal here is a `None` and not a failed parse.
fn from_pcs_tables<'a>(
    locate: impl Fn(&[u8]) -> Option<(usize, usize)>,
    slice: impl Fn((usize, usize)) -> Option<&'a [u8]>,
    lab_pcs: bool,
    channels: usize,
) -> (Option<Arc<Lut>>, IntentInverse, IntentInverse) {
    let inverse_at = locate(b"B2A1").or_else(|| locate(b"B2A0"));
    let inverse = inverse_at
        .and_then(&slice)
        .and_then(|table| parse_lut(table, lab_pcs, true, &mut None))
        .filter(|table| table.inputs() == 3 && table.outputs == channels)
        .map(Arc::new);
    let [perceptual, saturation] = [b"B2A0", b"B2A2"].map(|name| {
        locate(name)
            .filter(|at| Some(*at) != inverse_at)
            .and_then(&slice)
            .map_or(IntentInverse::Inverse, |tag| IntentInverse::Own {
                tag: Arc::from(tag),
                table: Arc::default(),
            })
    });
    (inverse, perceptual, saturation)
}

/// The lightness ISO/CD 18619 (2013) section 4.2.3 clamps a black point's L\* to.
///
/// The draft's own number, and the reason [`compensation`]'s division needs no guard of its
/// own: L\* = 50 is a relative luminance of 0.1842, so the scale factor is at most 1.226.
const MAX_BLACK_LIGHTNESS: f32 = 50.0;

/// The L\* of a connection-space XYZ.
///
/// `crate::colour::xyz_to_lab`'s first component, which is all ISO/CD 18619 (2013) section
/// 4.2.6 uses: the draft discards a black point's chromaticity before mapping with it.
fn lightness_of(xyz: [f32; 3]) -> f32 {
    crate::colour::xyz_to_lab(xyz)[0]
}

/// The relative luminance ISO/CD 18619 (2013) section 4.2.6 gives an L\*.
///
/// The CIE lightness function inverted, with the draft's own linear segment below L\* = 8 —
/// which is the CIE's own break point written as a division by 8 rather than by the cube of
/// 24/116, and is the same function. Its value at L\* = 100 is 1, so what it returns is
/// relative to the connection space's white rather than in tristimulus units.
fn pcs_luminance(lightness: f32) -> f32 {
    if lightness > 8.0 {
        ((lightness + 16.0) / 116.0).powi(3)
    } else {
        lightness * (24.0f32 / 116.0).powi(3) / 8.0
    }
}

/// ISO/CD 18619 (2013) section 4.2.6's mapping, as the scale and offset section 4.2.7 applies.
///
/// `XYZ_DST = scaleXYZ × XYZ_SRC + offsetXYZ`, where `scaleXYZ` is the ratio of the two black
/// points' distances from white and `offsetXYZ` carries the connection space's white point, so
/// the map is a blend of the source colour with a little white and leaves white itself fixed.
///
/// **The destination's black is zero here, and that is the draft's answer rather than this
/// tree's convenience.** Section 4.2.4 computes a non-LUT destination's black point by
/// section 4.2.2.2's function `D` over its vertex set; the destination of every conversion in
/// this crate is the display, whose profile is sRGB's matrix and tone curves — not LUT-based,
/// RGB, and reaching XYZ (0, 0, 0) at device (0, 0, 0). Its `DestinationBlackPoint` is
/// therefore L\* = 0 exactly, and section 4.2.5's estimation of a LUT destination's black —
/// the bulk of the draft — has nothing to run on. ADR 1253.
///
/// Where `lightness` is zero this is scale 1 and offset 0: the identity, which is what a
/// profile reaching the connection space's own black should get.
fn compensation(lightness: f32) -> (f32, [f32; 3]) {
    let source = pcs_luminance(lightness);
    // `source` cannot reach 1 — `MAX_BLACK_LIGHTNESS` caps it at 0.1842 — so the division is
    // safe by the clause's own clamp rather than by a test of this crate's.
    let scale = 1.0 / (1.0 - source);
    (scale, WHITE.map(|white| (1.0 - scale) * white))
}

/// Parses a `curv` or `para` tag, or answers `None` for one that states no curve: another type, a
/// parametric function ICC.1:2022 clause 10.18 does not define, or a tag shorter than it says.
fn parse_curve(tag: &[u8], over: &mut Option<Overrun>) -> Option<Curve> {
    match tag.get(..4)? {
        b"curv" => {
            let count = usize::try_from(u32_at(tag, 8)?).ok()?;
            match count {
                0 => Some(Curve::None),
                // A single entry is a u8Fixed8 gamma.
                1 => Some(Curve::Gamma(f32::from(u16_at(tag, 12)?) / 256.0)),
                _ => {
                    if count > MAX_CURVE_POINTS {
                        return reached(over, &ICC_CURVE_POINTS, count, MAX_CURVE_POINTS);
                    }
                    holds(tag, 12, count, 2)?;
                    let mut points = Vec::with_capacity(count);
                    for index in 0..count {
                        let at = 12usize.checked_add(index.checked_mul(2)?)?;
                        points.push(f32::from(u16_at(tag, at)?) / 65535.0);
                    }
                    Some(Curve::Sampled(points))
                }
            }
        }
        b"para" => {
            let kind = u16_at(tag, 8)?;
            // Types 0 to 4 take one, three, four, five and seven parameters.
            let needed = match kind {
                0 => 1,
                1 => 3,
                2 => 4,
                3 => 5,
                4 => 7,
                _ => return None,
            };
            let mut values = [0.0f32; 7];
            for (index, slot) in values.iter_mut().enumerate().take(needed) {
                *slot = fixed_at(tag, 12usize.checked_add(index.checked_mul(4)?)?)?;
            }
            Some(Curve::Parametric { kind, values })
        }
        _ => None,
    }
}

/// The medium's white in connection-space XYZ, for the absolute colorimetric intent.
///
/// A display's is the connection space's own by ICC.1:2022 clause 9.2.36's statement — "For
/// displays, the values specified shall be those of the PCS illuminant" — and ICC.1:2001-12
/// clause 6.4.27 said the same of a v2 profile, so a display profile's tag is not consulted:
/// the standard states the value, and the one profile class whose tag is known to disagree
/// with it (a 1998 sRGB carrying its monitor's D65) is a class the standard has already
/// answered for. `class` is the header's device class at bytes 12 to 15, which is what tells
/// the two apart.
///
/// Every other class reads the tag, and a profile that omits one keeps the connection space's
/// white, which makes the absolute intent the relative one: the derivation needs a value the
/// profile did not state, and inventing a paper colour is not a reading of anything.
fn media_white_of(class: &[u8], wtpt: Option<&[u8]>) -> [f32; 3] {
    if class == b"mntr" {
        return WHITE;
    }
    wtpt.filter(|tag| tag.get(..4) == Some(b"XYZ "))
        .and_then(|tag| Some([fixed_at(tag, 8)?, fixed_at(tag, 12)?, fixed_at(tag, 16)?]))
        .filter(|white| white.iter().all(|value| *value > 0.0 && value.is_finite()))
        .unwrap_or(WHITE)
}

/// Parses an `A2B` tag, with the one stage a `'Lab '` data colour space takes out of it.
///
/// A table that does not run from `channels` components to the connection space's three is refused
/// before it is read: a component the table does not take, or one it takes and nobody states, makes
/// a colour the file does not ([`states_a_table`]).
///
/// ISO 15076-1 section 10.10 confines an `mft` tag's matrix to an input colour space of
/// PCSXYZ. For a "from CIE" table [`parse_lut`] answers that from the connection space, which
/// is that table's input; for a "to CIE" table the input is the *data* colour space, and the
/// one such space §8.6.5.5 Table 67 admits that is not a device space is `'Lab '`.
fn lut_of(
    tag: &[u8],
    channels: usize,
    (lab_pcs, lab_data): (bool, bool),
    over: &mut Option<Overrun>,
) -> Option<Lut> {
    if !states_a_table(tag, false, channels) {
        return None;
    }
    let mut table = parse_lut(tag, lab_pcs, false, over)?;
    if lab_data {
        table.matrix = None;
    }
    Some(table)
}

/// Parses an `A2B` or `B2A` tag in any of its three encodings.
///
/// `from_pcs` says which: a "from CIE" table's *inputs* are the connection space, which
/// decides what its `mft` matrix applies to and which v4 tag type it is stored as.
fn parse_lut(tag: &[u8], lab_pcs: bool, from_pcs: bool, over: &mut Option<Overrun>) -> Option<Lut> {
    match (tag.get(..4)?, from_pcs) {
        (b"mft1", _) => parse_mft(tag, 1, (lab_pcs, from_pcs), over),
        (b"mft2", _) => parse_mft(tag, 2, (lab_pcs, from_pcs), over),
        (b"mAB ", false) => parse_v4_table(tag, lab_pcs, V4Table::AToB, over),
        (b"mBA ", true) => parse_v4_table(tag, lab_pcs, V4Table::BToA, over),
        _ => None,
    }
}

/// Parses the v2 `lut8Type` and `lut16Type` tags, which differ only in sample width.
fn parse_mft(
    tag: &[u8],
    width: usize,
    (lab_pcs, from_pcs): (bool, bool),
    over: &mut Option<Overrun>,
) -> Option<Lut> {
    let inputs = usize::from(*tag.get(8)?);
    let outputs = usize::from(*tag.get(9)?);
    let points = usize::from(*tag.get(10)?);
    if inputs == 0 || outputs == 0 || points < 2 || inputs > 8 {
        return None;
    }

    let mut matrix = [0.0f32; 9];
    for (index, slot) in matrix.iter_mut().enumerate() {
        *slot = fixed_at(tag, 12usize.checked_add(index.checked_mul(4)?)?)?;
    }
    // The identity is the overwhelmingly common case and applying it costs nine
    // multiplications per colour, so it is dropped rather than carried.
    // Exact comparison is intended: the identity is what a profile writes when it means
    // "no matrix", byte for byte, so anything else really is a matrix to apply.
    let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    #[expect(
        clippy::float_cmp,
        reason = "detecting the literal identity a profile writes, not comparing results"
    )]
    let matrix = (matrix != identity).then_some(matrix);
    // ISO 15076-1 section 10.10: the matrix "shall only be used when the input colour space is
    // PCSXYZ". A "from CIE" table's input is the connection space, so the question has an
    // answer here: it applies for an XYZ connection space and not for a Lab one.
    let matrix = matrix.filter(|_| !(from_pcs && lab_pcs));

    // `lut8` has fixed 256-entry tables; `lut16` states its own sizes.
    let (input_entries, output_entries, mut at) = if width == 1 {
        (256usize, 256usize, 48usize)
    } else {
        (
            usize::from(u16_at(tag, 48)?),
            usize::from(u16_at(tag, 50)?),
            52usize,
        )
    };
    if input_entries < 2 || output_entries < 2 {
        return None;
    }

    let read = |data: &[u8], at: usize| -> Option<f32> {
        if width == 1 {
            Some(f32::from(*data.get(at)?) / 255.0)
        } else {
            Some(f32::from(u16_at(data, at)?) / 65535.0)
        }
    };

    holds(tag, at, inputs.checked_mul(input_entries)?, width)?;
    let mut input = Vec::with_capacity(inputs);
    for _ in 0..inputs {
        let mut points = Vec::with_capacity(input_entries);
        for index in 0..input_entries {
            points.push(read(tag, at.checked_add(index.checked_mul(width)?)?)?);
        }
        at = at.checked_add(input_entries.checked_mul(width)?)?;
        input.push(Curve::Sampled(points));
    }

    let total = points
        .checked_pow(u32::try_from(inputs).ok()?)?
        .checked_mul(outputs)?;
    if total > MAX_CLUT {
        return reached(over, &ICC_CLUT_ENTRIES, total, MAX_CLUT);
    }
    holds(tag, at, total, width)?;
    let mut samples = Vec::with_capacity(total);
    for index in 0..total {
        samples.push(read(tag, at.checked_add(index.checked_mul(width)?)?)?);
    }
    at = at.checked_add(total.checked_mul(width)?)?;

    holds(tag, at, outputs.checked_mul(output_entries)?, width)?;
    let mut output = Vec::with_capacity(outputs);
    for _ in 0..outputs {
        let mut points = Vec::with_capacity(output_entries);
        for index in 0..output_entries {
            points.push(read(tag, at.checked_add(index.checked_mul(width)?)?)?);
        }
        at = at.checked_add(output_entries.checked_mul(width)?)?;
        output.push(Curve::Sampled(points));
    }

    // ICC.1:2022 clause 10.10: on its PCS side a `lut16Type` table states PCSLAB in the
    // legacy sixteen-bit encoding of Tables 42 and 43, whatever version the profile's header
    // states — clause 6.3.4.2's NOTE 3 names it one of the only two tag types that do. The
    // eight-bit encoding is the same in both versions, so `lut8Type` reads the modern one.
    let encoding = match (lab_pcs, width) {
        (false, _) => Encoding::Xyz,
        (true, 2) => Encoding::LabLegacy,
        (true, _) => Encoding::Lab,
    };
    Some(Lut {
        input,
        offsets: None,
        mid: Vec::new(),
        post_curves: Vec::new(),
        post_matrix: None,
        output,
        grid: vec![points; inputs],
        outputs,
        samples,
        matrix,
        encoding,
    })
}

/// Whether `tag` holds `count` values of `width` bytes from `at`, asked before room for them is
/// reserved: a table's header states its size, and a short tag stating a large one reserved up to
/// [`MAX_CLUT`] samples before its first read failed (review 2495, L07; ADR 5809).
fn holds(tag: &[u8], at: usize, count: usize, width: usize) -> Option<()> {
    (at.checked_add(count.checked_mul(width)?)? <= tag.len()).then_some(())
}

/// Reads a v4 tag's CLUT: grid sizes per input, a sample width, and the samples.
fn parse_clut(
    tag: &[u8],
    clut_at: usize,
    (inputs, outputs): (usize, usize),
    over: &mut Option<Overrun>,
) -> Option<(Vec<usize>, Vec<f32>)> {
    let mut grid = Vec::with_capacity(inputs);
    for index in 0..inputs {
        grid.push(usize::from(*tag.get(clut_at.checked_add(index)?)?));
    }
    if grid.iter().any(|points| *points < 2) {
        return None;
    }
    let width = usize::from(*tag.get(clut_at.checked_add(16)?)?);
    if width != 1 && width != 2 {
        return None;
    }
    let total = grid
        .iter()
        .try_fold(outputs, |acc, points| acc.checked_mul(*points))?;
    if total > MAX_CLUT {
        return reached(over, &ICC_CLUT_ENTRIES, total, MAX_CLUT);
    }
    let start = clut_at.checked_add(20)?;
    holds(tag, start, total, width)?;
    let mut samples = Vec::with_capacity(total);
    for index in 0..total {
        let at = start.checked_add(index.checked_mul(width)?)?;
        samples.push(if width == 1 {
            f32::from(*tag.get(at)?) / 255.0
        } else {
            f32::from(u16_at(tag, at)?) / 65535.0
        });
    }
    Some((grid, samples))
}

/// Which of ICC.1:2022's two version 4 lookup-table types a tag is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum V4Table {
    /// `lutAToBType`, clause 10.12: A curves, CLUT, M curves, matrix, B curves.
    AToB,
    /// `lutBToAType`, clause 10.13: B curves, matrix, M curves, CLUT, A curves.
    BToA,
}

/// Parses a version 4 `lutAToBType` (`mAB `) or `lutBToAType` (`mBA `) tag.
///
/// The two types share one header — the offsets to the B curves, the matrix, the M curves, the
/// CLUT and the A curves, in that order (Tables 45 and 47) — and run their five elements in
/// opposite orders. Clauses 10.12.1 and 10.13.1 each permit four combinations of them, and
/// every one is evaluated: an element whose offset is zero is not present and its operation is
/// not performed, which is the identity, so each combination is the full pipeline with the
/// absent stages skipped. This parser does not hold a tag to those four: a tag naming a fifth
/// combination is read by the same rule, because what it states is still arithmetic with one
/// answer.
///
/// What is refused is a tag whose elements cannot be joined: no CLUT where the input and output
/// counts differ, which clauses 10.12.3 and 10.13.5 forbid because nothing else changes the
/// count, and a matrix on a side that is not three channels wide, which clause
/// 10.12.5's three rows cannot be applied to (clause 10.13.3 says so outright). Such a tag states
/// no transform, and ISO 32000-2 Table 65's `/Alternate` is for exactly that case.
fn parse_v4_table(
    tag: &[u8],
    lab_pcs: bool,
    kind: V4Table,
    over: &mut Option<Overrun>,
) -> Option<Lut> {
    let inputs = usize::from(*tag.get(8)?);
    let outputs = usize::from(*tag.get(9)?);
    let bounded = match kind {
        V4Table::AToB => inputs <= 8,
        // A "from CIE" table's input is the connection space, which has three components.
        V4Table::BToA => inputs == 3 && outputs <= MAX_INPUTS,
    };
    if inputs == 0 || outputs == 0 || !bounded {
        return None;
    }

    let offset = |at: usize| -> Option<usize> { usize::try_from(u32_at(tag, at)?).ok() };
    let (b_at, matrix_at, m_at, clut_at, a_at) = (
        offset(12)?,
        offset(16)?,
        offset(20)?,
        offset(24)?,
        offset(28)?,
    );

    // Curves are stored consecutively, each padded to a four-byte boundary. An absent set is
    // one identity per channel, so that [`Lut::inputs`] counts a table's inputs whichever of
    // its stages the tag states.
    let curves = |start: usize, count: usize, over: &mut Option<Overrun>| -> Option<Vec<Curve>> {
        if start == 0 {
            return Some(vec![Curve::None; count]);
        }
        let mut out = Vec::with_capacity(count);
        let mut at = start;
        for _ in 0..count {
            let rest = tag.get(at..)?;
            out.push(parse_curve(rest, over)?);
            at = at.checked_add(curve_length(rest)?)?;
            at = at.checked_add(at.wrapping_neg() % 4)?;
        }
        Some(out)
    };
    let matrix = if matrix_at == 0 {
        None
    } else {
        let mut matrix = [0.0f32; 12];
        for (index, slot) in matrix.iter_mut().enumerate() {
            *slot = fixed_at(tag, matrix_at.checked_add(index.checked_mul(4)?)?)?;
        }
        Some(matrix)
    };

    let (grid, samples) = if clut_at == 0 {
        if inputs != outputs {
            return None;
        }
        (Vec::new(), Vec::new())
    } else {
        parse_clut(tag, clut_at, (inputs, outputs), over)?
    };

    // The matrix sits on the CLUT's output side in a `mAB ` tag and on its input side in a
    // `mBA ` one, and it is three channels wide either way.
    let (input, offsets, mid, post_curves, post_matrix, output) = match kind {
        V4Table::AToB => {
            if matrix.is_some() && outputs != 3 {
                return None;
            }
            // The B curves are the last stage and act on the output, so they take that role
            // here; the M curves and the matrix sit between the table and them.
            (
                curves(a_at, inputs, over)?,
                None,
                Vec::new(),
                curves(m_at, outputs, over)?,
                matrix,
                curves(b_at, outputs, over)?,
            )
        }
        // The B curves are this table's input and the A curves its output, and the matrix and
        // M curves shape the connection space before the table.
        V4Table::BToA => (
            curves(b_at, inputs, over)?,
            matrix,
            curves(m_at, inputs, over)?,
            Vec::new(),
            None,
            curves(a_at, outputs, over)?,
        ),
    };

    Some(Lut {
        input,
        offsets,
        mid,
        post_curves,
        post_matrix,
        output,
        grid,
        outputs,
        samples,
        matrix: None,
        // A v4 tag always uses the modern encoding, whatever the profile's version says
        // (clause 6.3.4.2).
        encoding: if lab_pcs {
            Encoding::Lab
        } else {
            Encoding::Xyz
        },
    })
}

/// The byte length of a curve tag, for walking a list of them.
fn curve_length(tag: &[u8]) -> Option<usize> {
    match tag.get(..4)? {
        b"curv" => {
            let count = usize::try_from(u32_at(tag, 8)?).ok()?;
            12usize.checked_add(count.checked_mul(2)?)
        }
        b"para" => {
            let needed: usize = match u16_at(tag, 8)? {
                0 => 1,
                1 => 3,
                2 => 4,
                3 => 5,
                4 => 7,
                _ => return None,
            };
            12usize.checked_add(needed.checked_mul(4)?)
        }
        _ => None,
    }
}

/// How a lookup table's outputs encode the connection space.
///
/// A table stores integers; what they mean depends on the connection space and, for Lab,
/// on the profile's version. Decoding this wrongly is the classic ICC error, because the
/// result is a smooth, plausible image in entirely the wrong colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    /// `XYZ`, where `1.0` is stored as `0x8000` — so the range runs a little past one.
    Xyz,
    /// `L*a*b*` as ICC v4 encodes it: the full integer range spans each axis.
    Lab,
    /// `L*a*b*` as ICC v2's sixteen-bit tables encode it, with `L*` = 100 at `0xFF00`
    /// rather than `0xFFFF`.
    ///
    /// The difference is a factor of 65535/65280, about 0.4% — small enough to look like
    /// rounding, large enough to shift every colour on the page.
    LabLegacy,
}

impl Encoding {
    /// Turns connection-space values into the normalised inputs a "from CIE" table reads.
    ///
    /// [`Self::decode`] run backwards, written beside it so that the two cannot drift;
    /// `an_encoding_round_trips_through_its_inverse` holds them together.
    fn encode(self, values: [f32; 3]) -> [f32; 3] {
        let at = |index: usize| values.get(index).copied().unwrap_or(0.0);
        match self {
            Self::Xyz => [
                at(0) * 32768.0 / 65535.0,
                at(1) * 32768.0 / 65535.0,
                at(2) * 32768.0 / 65535.0,
            ],
            Self::Lab => [
                at(0) / 100.0,
                (at(1) + 128.0) / 255.0,
                (at(2) + 128.0) / 255.0,
            ],
            Self::LabLegacy => {
                let scale = 65280.0 / 65535.0;
                [
                    at(0) / 100.0 * scale,
                    (at(1) + 128.0) / 255.0 * scale,
                    (at(2) + 128.0) / 255.0 * scale,
                ]
            }
        }
    }

    /// Turns a table's normalised outputs into actual connection-space values.
    fn decode(self, values: [f32; 3]) -> [f32; 3] {
        let at = |index: usize| values.get(index).copied().unwrap_or(0.0);
        match self {
            // The table normalised by 65535, but the encoding puts 1.0 at 0x8000.
            Self::Xyz => [
                at(0) * 65535.0 / 32768.0,
                at(1) * 65535.0 / 32768.0,
                at(2) * 65535.0 / 32768.0,
            ],
            Self::Lab => [at(0) * 100.0, at(1) * 255.0 - 128.0, at(2) * 255.0 - 128.0],
            Self::LabLegacy => {
                let scale = 65535.0 / 65280.0;
                [
                    (at(0) * scale) * 100.0,
                    (at(1) * scale) * 255.0 - 128.0,
                    (at(2) * scale) * 255.0 - 128.0,
                ]
            }
        }
    }
}

/// Profiles assembled byte by byte, for this module's tests and `crate::colour`'s.
///
/// Everything here is positional, so each builder doubles as a statement of the layout the
/// parser is expected to read.
#[cfg(test)]
pub(crate) mod fixtures {
    #![expect(
        clippy::arithmetic_side_effects,
        reason = "layout arithmetic on a fixture's own constants, which cannot overflow"
    )]

    /// A profile of `version` over `space` and `pcs`, holding `tags` in order.
    ///
    /// A 128-byte header, the tag count, one 12-byte entry per tag, then the tags themselves.
    pub(crate) fn profile_of(
        space: [u8; 4],
        pcs: [u8; 4],
        version: u8,
        tags: &[([u8; 4], Vec<u8>)],
    ) -> Vec<u8> {
        let mut out = vec![0u8; 128];
        out[8] = version;
        out[12..16].copy_from_slice(b"prtr");
        out[16..20].copy_from_slice(&space);
        out[20..24].copy_from_slice(&pcs);
        out[36..40].copy_from_slice(b"acsp");
        out.extend_from_slice(&u32::try_from(tags.len()).expect("small").to_be_bytes());
        let mut offset = 128 + 4 + 12 * tags.len();
        for (name, tag) in tags {
            out.extend_from_slice(name);
            out.extend_from_slice(&u32::try_from(offset).expect("small").to_be_bytes());
            out.extend_from_slice(&u32::try_from(tag.len()).expect("small").to_be_bytes());
            offset += tag.len();
        }
        for (_, tag) in tags {
            out.extend_from_slice(tag);
        }
        out
    }

    /// An `mft2` tag with two grid points per axis and identity curves, so that the table
    /// *is* its corners and the profile's own interpolation fills in between them.
    ///
    /// Sizes, matrix, input curves, CLUT, output curves, in that order. `clut` holds the
    /// corners with the *last* input varying fastest, which is ICC's own order.
    pub(crate) fn mft2_tag(inputs: usize, outputs: usize, clut: &[u16]) -> Vec<u8> {
        mft2_grid_tag(inputs, outputs, 2, clut)
    }

    /// An `mft2` tag like [`mft2_tag`] with `grid` points per axis, for a table whose size is
    /// the point of the test: `clut` holds `grid` to the `inputs` entries of `outputs` samples.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    pub(crate) fn mft2_grid_tag(
        inputs: usize,
        outputs: usize,
        grid: usize,
        clut: &[u16],
    ) -> Vec<u8> {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"mft2");
        tag.extend_from_slice(&[0; 4]);
        tag.push(u8::try_from(inputs).expect("small"));
        tag.push(u8::try_from(outputs).expect("small"));
        tag.push(u8::try_from(grid).expect("small"));
        tag.push(0);
        for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag.extend_from_slice(&2u16.to_be_bytes());
        tag.extend_from_slice(&2u16.to_be_bytes());
        for _ in 0..inputs {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }
        assert_eq!(
            clut.len(),
            grid.pow(u32::try_from(inputs).expect("small")) * outputs,
            "a sample per grid point and output"
        );
        for value in clut {
            tag.extend_from_slice(&value.to_be_bytes());
        }
        for _ in 0..outputs {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }
        tag
    }

    /// A `mBA ` tag over three inputs: no B curves, `matrix` if given, no M curves, a 2×2×2
    /// table of sixteen-bit samples, no A curves — the five offsets in the header slots
    /// ISO 15076-1 section 10.11 gives them, and a zero offset for a stage that is absent.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    pub(crate) fn mba_tag(outputs: usize, clut: &[u16], matrix: Option<[f32; 12]>) -> Vec<u8> {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"mBA ");
        tag.extend_from_slice(&[0; 4]);
        tag.push(3);
        tag.push(u8::try_from(outputs).expect("small"));
        tag.extend_from_slice(&[0; 2]);
        let matrix_at: u32 = if matrix.is_some() { 32 } else { 0 };
        let clut_at: u32 = 32 + if matrix.is_some() { 48 } else { 0 };
        for at in [0u32, matrix_at, 0, clut_at, 0] {
            tag.extend_from_slice(&at.to_be_bytes());
        }
        if let Some(matrix) = matrix {
            for value in matrix {
                tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
            }
        }
        let mut grid = [0u8; 16];
        grid[..3].copy_from_slice(&[2, 2, 2]);
        tag.extend_from_slice(&grid);
        tag.push(2);
        tag.extend_from_slice(&[0; 3]);
        assert_eq!(clut.len(), 8 * outputs, "a corner per grid point");
        for value in clut {
            tag.extend_from_slice(&value.to_be_bytes());
        }
        tag
    }

    /// An `XYZ ` tag stating one colour, which is what `wtpt` is.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    pub(crate) fn xyz_tag(xyz: [f32; 3]) -> Vec<u8> {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"XYZ ");
        tag.extend_from_slice(&[0; 4]);
        for value in xyz {
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag
    }

    /// A "from CIE" table whose corners state one minus each input on the three chromatic
    /// inks and no black — an affine rule, so trilinear interpolation of the corners *is* the
    /// rule and a test's expected value is `1 − input` and nothing else.
    pub(crate) fn complement_clut() -> Vec<u16> {
        let mut clut = Vec::with_capacity(32);
        for corner in 0..8usize {
            for axis in 0..3usize {
                let high = (corner >> (2 - axis)) & 1 == 1;
                clut.push(if high { 0 } else { 0xFFFF });
            }
            clut.push(0);
        }
        clut
    }

    /// A "to CIE" table of a press whose black ink alone darkens: `XYZ = D50 × (1 − 0.9 k)`,
    /// so its darkest colour is a tenth of white and black point compensation has a range
    /// to align.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    pub(crate) fn black_only_clut() -> Vec<u16> {
        let mut clut = Vec::with_capacity(48);
        for corner in 0..16usize {
            let black = if corner & 1 == 1 { 1.0f32 } else { 0.0 };
            for white in super::WHITE {
                clut.push((white * (1.0 - 0.9 * black) * 32768.0) as u16);
            }
        }
        clut
    }

    /// A v2 CMYK profile over an XYZ connection space carrying both directions:
    /// [`black_only_clut`] out and [`complement_clut`] in.
    pub(crate) fn two_way_cmyk_profile() -> Vec<u8> {
        profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"B2A1", mft2_tag(3, 4, &complement_clut())),
            ],
        )
    }

    /// A v2 CMYK profile whose three "from CIE" tables each answer one ink, whatever the colour:
    /// `B2A0` (perceptual) a fifth of cyan, `B2A1` (colorimetric) a fifth of magenta, `B2A2`
    /// (saturation) a fifth of yellow — so which table converted a colour is read off the ink it
    /// came back in. Its "to CIE" side is [`black_only_clut`]'s.
    pub(crate) fn intent_tables_cmyk_profile() -> Vec<u8> {
        let constant = |ink: usize| {
            let mut clut = Vec::with_capacity(32);
            for _ in 0..8 {
                for axis in 0..4usize {
                    clut.push(if axis == ink { 0x3333 } else { 0 });
                }
            }
            clut
        };
        profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"B2A0", mft2_tag(3, 4, &constant(0))),
                (*b"B2A1", mft2_tag(3, 4, &constant(1))),
                (*b"B2A2", mft2_tag(3, 4, &constant(2))),
            ],
        )
    }

    /// A press whose darkest colour is its black ink alone, not its four inks together.
    ///
    /// Ink limiting is why a real press behaves this way and why ISO/CD 18619 (2013) section
    /// 4.2.2.2 states four vertices for CMYK rather than two: laying all four inks on at once
    /// floods the paper and comes back lighter than the black ink by itself. The corners are
    /// `XYZ = D50 x f`, with `f` a twentieth for black alone, three tenths for full ink, a
    /// quarter for the three chromatic inks together and one for paper.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    pub(crate) fn ink_limited_clut() -> Vec<u16> {
        let mut clut = Vec::with_capacity(48);
        for corner in 0..16usize {
            // The last axis varies fastest, so bit 0 is the black ink and bits 3, 2 and 1 are
            // cyan, magenta and yellow.
            let black = corner & 1 == 1;
            let chromatic = corner >> 1 != 0;
            let level = match (chromatic, black) {
                (true, true) => 0.30f32,
                (false, true) => 0.05,
                (true, false) => 0.25,
                (false, false) => 1.0,
            };
            for white in super::WHITE {
                clut.push((white * level * 32768.0) as u16);
            }
        }
        clut
    }

    /// [`ink_limited_clut`] as a profile, with no "from CIE" table: not output-capable, so
    /// ISO/CD 18619 (2013) section 4.2.3 sends it to the vertex walk.
    pub(crate) fn ink_limited_cmyk_profile() -> Vec<u8> {
        profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[(*b"A2B1", mft2_tag(4, 3, &ink_limited_clut()))],
        )
    }

    /// The same press with its "to CIE" table only.
    pub(crate) fn one_way_cmyk_profile() -> Vec<u8> {
        profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[(*b"A2B1", mft2_tag(4, 3, &black_only_clut()))],
        )
    }

    /// A `curveType` stating one gamma, ICC.1:2022 clause 10.6's one-entry form: the entry is a
    /// `u8Fixed8Number`, padded to the four-byte boundary clause 10.12.1 puts every element on.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's gammas are written as the fixed-point values they encode"
    )]
    pub(crate) fn gamma_curve(gamma: f32) -> Vec<u8> {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"curv");
        tag.extend_from_slice(&[0; 4]);
        tag.extend_from_slice(&1u32.to_be_bytes());
        tag.extend_from_slice(&((gamma * 256.0) as u16).to_be_bytes());
        tag.extend_from_slice(&[0; 2]);
        tag
    }

    /// The processing elements of a `mAB ` or `mBA ` tag, each `None` where the tag states none.
    ///
    /// Curves are given as gammas, one per channel the element has; the CLUT has two grid
    /// points an axis and its samples in ICC's order, the last input varying fastest.
    #[derive(Default)]
    pub(crate) struct Stages<'a> {
        /// The "B" curves.
        pub(crate) b: Option<&'a [f32]>,
        /// The matrix, `e1` to `e12`: nine coefficients row by row, then three offsets.
        pub(crate) matrix: Option<[f32; 12]>,
        /// The "M" curves.
        pub(crate) m: Option<&'a [f32]>,
        /// The CLUT's samples, sixteen bits each.
        pub(crate) clut: Option<&'a [u16]>,
        /// The "A" curves.
        pub(crate) a: Option<&'a [f32]>,
    }

    /// A `lutAToBType` (`mAB `) or `lutBToAType` (`mBA `) tag over `inputs` and `outputs`.
    ///
    /// The two types share Tables 45 and 47's header: the offsets to the B curves, the matrix,
    /// the M curves, the CLUT and the A curves at bytes 12, 16, 20, 24 and 28, a zero offset for
    /// an element that is absent (ICC.1:2022 clauses 10.12.1 and 10.13.1). The elements follow
    /// in that order, each on a four-byte boundary; a CLUT's header is clause 10.12.3's, sixteen
    /// grid sizes, a precision byte and three pad bytes.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    pub(crate) fn v4_lut_tag(
        signature: [u8; 4],
        inputs: usize,
        outputs: usize,
        stages: &Stages<'_>,
    ) -> Vec<u8> {
        let curves =
            |gammas: &[f32]| -> Vec<u8> { gammas.iter().flat_map(|g| gamma_curve(*g)).collect() };
        let b = stages.b.map(curves);
        let matrix = stages.matrix.map(|matrix| {
            matrix
                .iter()
                .flat_map(|value| ((value * 65536.0).round() as i32).to_be_bytes())
                .collect::<Vec<u8>>()
        });
        let m = stages.m.map(curves);
        let clut = stages.clut.map(|samples| {
            let mut out = vec![0u8; 16];
            out[..inputs].fill(2);
            out.push(2);
            out.extend_from_slice(&[0; 3]);
            assert_eq!(
                samples.len(),
                (1 << inputs) * outputs,
                "a corner per output"
            );
            for value in samples {
                out.extend_from_slice(&value.to_be_bytes());
            }
            out.resize(out.len().next_multiple_of(4), 0);
            out
        });
        let a = stages.a.map(curves);

        let mut tag = Vec::new();
        tag.extend_from_slice(&signature);
        tag.extend_from_slice(&[0; 4]);
        tag.push(u8::try_from(inputs).expect("small"));
        tag.push(u8::try_from(outputs).expect("small"));
        tag.extend_from_slice(&[0; 2]);
        let mut body = Vec::new();
        let mut offsets = Vec::new();
        for element in [b, matrix, m, clut, a] {
            if let Some(bytes) = element {
                offsets.push(u32::try_from(32 + body.len()).expect("small"));
                body.extend_from_slice(&bytes);
            } else {
                offsets.push(0);
            }
        }
        for offset in offsets {
            tag.extend_from_slice(&offset.to_be_bytes());
        }
        tag.extend_from_slice(&body);
        tag
    }
}

/// The lookup-table shapes, encodings, connection spaces and intent order of review 2344.
#[cfg(test)]
mod stage_tests;

#[cfg(test)]
mod tests {
    use super::fixtures::{
        black_only_clut, complement_clut, gamma_curve, ink_limited_cmyk_profile,
        intent_tables_cmyk_profile, mba_tag, mft2_grid_tag, mft2_tag, one_way_cmyk_profile,
        profile_of, two_way_cmyk_profile, xyz_tag,
    };
    use super::{A2b, Encoding, Identification, Profile, Rendering, Transform, WHITE};

    /// The profile this program ships for `doc/questions/A18`'s output intent, read out of the
    /// file rather than off the page that offers it — which is what `data/icc/PROVENANCE.md`
    /// records having done by hand, and this is the same reading done by the code that will
    /// embed it.
    #[test]
    fn the_shipped_srgb_profile_states_its_class_space_and_terms() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");
        let stated = Identification::read(bytes).expect("the shipped profile is a profile");
        assert_eq!(&stated.class, b"mntr", "a monitor profile");
        assert_eq!(&stated.space, b"RGB ", "over RGB");
        assert_eq!(stated.version, (2, 0, 0), "ICC version 2.0.0");
        assert_eq!(stated.description.as_deref(), Some("sRGB2014"));
        assert_eq!(
            stated.copyright.as_deref(),
            Some("Copyright International Color Consortium, 2015"),
            "the tag ISO 15076-1 puts a profile's terms of use in"
        );
    }

    /// The shipped sRGB profile, read as an `ICCBased` *source*, is the identity to the level.
    ///
    /// ISO 32000-2 §8.6.5.7: "In cases where a source colour space accurately represents the
    /// particular output device being used, a PDF processor should avoid converting the
    /// component colour values but use the source values directly as output values." This
    /// device is an sRGB screen and the ICC's own sRGB profile is the source that represents
    /// it, so the profile route — tone curves and matrix to D50 XYZ, then the one matrix that
    /// turns an XYZ into a pixel — has to land where the pass-through the clause asks for
    /// would, or every document embedding the commonest profile there is would draw its
    /// `DeviceRGB` and its `ICCBased` colours apart. The clause is a `should` and this tree
    /// takes the conversion rather than the shortcut, which is fine exactly as long as the
    /// two agree; this is the measurement that they do, over a 9 × 9 × 9 grid, held to one
    /// level of 255 on every channel.
    #[test]
    fn the_shipped_srgb_profile_is_the_identity_through_the_profile_route() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");
        let profile = Profile::parse(bytes).expect("the shipped profile builds a transform");
        assert_eq!(profile.channels(), 3);

        let mut worst = 0.0f32;
        let mut at = [0.0f32; 3];
        for r in 0..=8u8 {
            for g in 0..=8u8 {
                for b in 0..=8u8 {
                    let input = [f32::from(r) / 8.0, f32::from(g) / 8.0, f32::from(b) / 8.0];
                    let out = profile.to_rgb(&input);
                    let gap = [
                        (out.r - input[0]).abs(),
                        (out.g - input[1]).abs(),
                        (out.b - input[2]).abs(),
                    ]
                    .into_iter()
                    .fold(0.0f32, f32::max);
                    if gap > worst {
                        worst = gap;
                        at = input;
                    }
                }
            }
        }
        assert!(
            worst * 255.0 <= 1.0,
            "sRGB through its own profile moved {at:?} by {} of 255",
            worst * 255.0
        );
    }

    #[test]
    fn bytes_that_are_not_a_profile_are_not_read_as_one() {
        assert_eq!(Identification::read(&[0u8; 200]), None, "no acsp signature");
        assert_eq!(Identification::read(b"short"), None, "no header at all");
    }

    /// A v4 profile states both tags as `multiLocalizedUnicodeType`, so the v2 reading alone
    /// would answer nothing for a press profile somebody supplies.
    #[test]
    fn a_multi_localized_tag_is_read_as_the_other_two_are() {
        let mut tag = b"mluc\0\0\0\0".to_vec();
        tag.extend_from_slice(&1u32.to_be_bytes());
        tag.extend_from_slice(&12u32.to_be_bytes());
        tag.extend_from_slice(b"enUS");
        let text: Vec<u8> = "Held by somebody"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        tag.extend_from_slice(&u32::try_from(text.len()).expect("small").to_be_bytes());
        tag.extend_from_slice(&28u32.to_be_bytes());
        tag.extend_from_slice(&text);
        let profile = profile_of(*b"CMYK", *b"XYZ ", 4, &[(*b"cprt", tag)]);
        let stated = Identification::read(&profile).expect("a profile");
        assert_eq!(stated.copyright.as_deref(), Some("Held by somebody"));
        assert_eq!(stated.description, None, "no desc tag was written");
    }

    /// ICC.1 section 7.2.18 read against a profile whose publisher applied the same clause.
    ///
    /// The ICC's own sRGB2014 profile states a `Profile ID`, which by that clause is the MD5 the
    /// clause's method gives. Whoever wrote the profile ran the method; this runs it again and
    /// the two are compared — the one form of check available for a calculation whose expected
    /// value is defined by a procedure rather than stated as a number. `CLAUDE.md` principle 5's
    /// direction of inference is the one that applies: agreement raises confidence that the
    /// clause was read correctly.
    #[test]
    fn the_shipped_profile_states_the_identifier_the_clause_computes() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");
        let stated = super::stated_id(bytes).expect("the shipped profile states a Profile ID");
        assert_eq!(
            Some(stated),
            super::computed_id(bytes),
            "the stated identifier is the one section 7.2.18's method gives"
        );
        assert_eq!(
            super::profile_id(bytes),
            Some(stated),
            "a profile that states an identifier is taken at its word"
        );
    }

    /// The three fields the clause zeroes are the three a profile may be re-tagged in.
    #[test]
    fn re_tagging_a_profile_does_not_change_the_identifier_it_computes() {
        let original: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");
        let mut retagged = original.to_vec();
        // Profile flags (bytes 44 to 47), rendering intent (bytes 64 to 67) and the Profile ID
        // field itself (bytes 84 to 99), each given a value the shipped profile does not have.
        retagged[44..48].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        retagged[64..68].copy_from_slice(&3u32.to_be_bytes());
        retagged[84..100].copy_from_slice(&[0xFF; 16]);
        assert_eq!(
            super::computed_id(&retagged),
            super::computed_id(original),
            "the calculation is blind to the three fields section 7.2.18 zeroes"
        );
        assert_eq!(
            super::stated_id(&retagged),
            Some([0xFF; 16]),
            "the field itself is read as it stands"
        );
    }

    /// A zero field means no identifier has been calculated, not an identifier of zero.
    #[test]
    fn a_zero_profile_id_field_states_no_identifier() {
        let mut profile = profile_of(*b"CMYK", *b"Lab ", 2, &[]);
        let size = u32::try_from(profile.len()).expect("small");
        profile[0..4].copy_from_slice(&size.to_be_bytes());
        assert_eq!(super::stated_id(&profile), None, "sixteen zero bytes");
        assert_eq!(
            super::profile_id(&profile),
            super::computed_id(&profile),
            "so the identifier is the computed one"
        );
        // Independently of this code: `md5sum` over the same 132 bytes.
        let expected = "c02f685c5206b3059282c07b25ad43d1";
        let computed = super::computed_id(&profile).expect("a profile whose size field fits");
        let hex = computed.iter().fold(String::new(), |mut text, byte| {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
            text
        });
        assert_eq!(hex, expected, "RFC 1321's MD5 over the profile");
    }

    /// The size field decides how much is hashed, so one that overruns the bytes decides nothing.
    #[test]
    fn a_size_field_larger_than_the_profile_computes_no_identifier() {
        let mut profile = profile_of(*b"CMYK", *b"Lab ", 2, &[]);
        profile[0..4].copy_from_slice(&9999u32.to_be_bytes());
        assert_eq!(super::computed_id(&profile), None);
        assert_eq!(
            super::profile_id(&profile),
            None,
            "and no identifier at all"
        );
    }

    /// The tag table is walked by signature alone, which is what a required-tag rule asks.
    #[test]
    fn a_tag_table_is_searched_by_signature() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");
        assert!(super::has_tag(bytes, *b"desc"), "the profile names itself");
        assert!(super::has_tag(bytes, *b"cprt"), "and states its terms");
        assert!(
            !super::has_tag(bytes, *b"A2B0"),
            "a matrix profile carries no lookup table"
        );
        assert!(
            !super::has_tag(b"not a profile", *b"desc"),
            "a table that cannot be read names nothing"
        );
    }

    /// A real CMYK profile, taken from the pdf.js corpus at test time.
    ///
    /// Read from the corpus rather than checked in: an ICC profile is a third party's
    /// copyrighted work, and this crate has no business redistributing one to test with.
    fn corpus_cmyk_profile() -> Option<Vec<u8>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/bug886717.pdf");
        let bytes = std::fs::read(path).ok()?;
        let document = pdf_syntax::Document::open(bytes).ok()?;
        for number in document.xref().object_numbers() {
            let object = document.get(pdf_syntax::ObjectId {
                number,
                generation: 0,
            });
            let Some(stream) = object.as_stream() else {
                continue;
            };
            let Some(data) = document.decoded_stream_data(stream) else {
                continue;
            };
            if data.len() > 128
                && data.get(36..40) == Some(b"acsp")
                && data.get(16..20) == Some(b"CMYK")
            {
                return Some(data.to_vec());
            }
        }
        None
    }

    fn bytes(colour: pdf_render::Color) -> (u8, u8, u8) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0.0..=1.0 before scaling"
        )]
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        (byte(colour.r), byte(colour.g), byte(colour.b))
    }

    /// Assembles a v2 ICC profile with a single `A2B1` lookup table.
    ///
    /// Everything here is positional, so it doubles as a statement of the layout the parser
    /// is expected to read: a 128-byte header, a tag count, one 12-byte tag entry, then the
    /// `mft2` tag itself — sizes, input curves, CLUT, output curves, in that order.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    fn lut16_profile(space: [u8; 4], pcs: [u8; 4], clut: &[u16], outputs: usize) -> Vec<u8> {
        let mut header = vec![0u8; 128];
        // Major version 2. A `lut16Type` table reads PCSLAB in the legacy encoding whatever the
        // version is (ICC.1:2022 clause 10.10), so the byte selects nothing these tests read.
        header[8] = 2;
        header[16..20].copy_from_slice(&space);
        header[20..24].copy_from_slice(&pcs);
        header[36..40].copy_from_slice(b"acsp");

        let mut tag = Vec::new();
        tag.extend_from_slice(b"mft2");
        tag.extend_from_slice(&[0; 4]);
        tag.push(1); // one input channel
        tag.push(u8::try_from(outputs).expect("small"));
        tag.push(2); // two grid points, so the CLUT is just the two ends
        tag.push(0);
        for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag.extend_from_slice(&2u16.to_be_bytes()); // input table entries
        tag.extend_from_slice(&2u16.to_be_bytes()); // output table entries
        // An identity input curve, the CLUT, then identity output curves.
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
        for value in clut {
            tag.extend_from_slice(&value.to_be_bytes());
        }
        for _ in 0..outputs {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }

        let mut out = header;
        out.extend_from_slice(&1u32.to_be_bytes()); // one tag
        out.extend_from_slice(b"A2B1");
        out.extend_from_slice(&144u32.to_be_bytes()); // 128 + 4 + 12
        out.extend_from_slice(&u32::try_from(tag.len()).expect("small").to_be_bytes());
        out.extend_from_slice(&tag);
        out
    }

    /// The PCS decoding must follow the ICC encoding, which is not a plain 0..1 scaling.
    ///
    /// XYZ in a lookup table is `u1Fixed15`: `0x8000` is 1.0, so the representable range
    /// runs a little past one rather than stopping at it. Reading the entries as a fraction
    /// of `0xFFFF` — the obvious thing, and what every other table in the format does —
    /// halves every value, which turns white into a mid grey and every colour into a darker
    /// version of itself. That is a difference no test comparing colours *within* one
    /// rendering can see, since everything moves together.
    ///
    /// So the CLUT here holds D50 white in that encoding and the profile must produce
    /// white. `0.9642 × 32768` is 31596; the entry read as a fraction of `0xFFFF` would be
    /// 0.482, and the result a grey around 187.
    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    fn xyz_in_a_lookup_table_is_decoded_as_the_icc_encoding_specifies() {
        let white = [
            (0.964_2 * 32768.0) as u16,
            32768,
            (0.824_9 * 32768.0) as u16,
        ];
        // Grid point zero is black, grid point one is the white above.
        let clut = [0, 0, 0, white[0], white[1], white[2]];
        let profile = Profile::parse(&lut16_profile(*b"GRAY", *b"XYZ ", &clut, 3))
            .expect("the assembled profile parses");

        assert_eq!(bytes(profile.to_rgb(&[1.0])), (255, 255, 255));
        assert_eq!(bytes(profile.to_rgb(&[0.0])), (0, 0, 0));
    }

    /// Interpolation between grid points is linear in the connection space.
    ///
    /// With two grid points there is nothing to interpolate *between* except the ends, so
    /// the midpoint is exactly half the white point in XYZ — and half of D50's Y is 0.5,
    /// which sRGB encodes as 188 rather than 128. That the answer is not 128 is the point:
    /// interpolating after the transfer curve rather than before it would give 128, and
    /// would be wrong by 60 levels in the middle of every gradient.
    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    fn the_lookup_table_interpolates_in_the_connection_space() {
        let white = [
            (0.964_2 * 32768.0) as u16,
            32768,
            (0.824_9 * 32768.0) as u16,
        ];
        let clut = [0, 0, 0, white[0], white[1], white[2]];
        let profile = Profile::parse(&lut16_profile(*b"GRAY", *b"XYZ ", &clut, 3))
            .expect("the assembled profile parses");

        let (r, g, b) = bytes(profile.to_rgb(&[0.5]));
        // Neutral to within a level: the white point's components do not land on exact
        // multiples of 1/32768, so the fixture's own encoding of them is a fraction of a
        // level off. That is the table's precision, not the interpolation's.
        assert!(
            (187..=189).contains(&r) && r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1,
            "half of D50 white is a neutral 188, got {r},{g},{b}"
        );
    }

    /// A profile that cannot reach black has its range stretched so that it does.
    ///
    /// PDF 2.0 Application Note 001 defines this as "aligning the darkest colour that could
    /// be described by the colour space of the data ... with the darkest colour that the
    /// output profile for the display device ... can produce". Here the profile's darkest
    /// colour is a tenth of the white point, and the display's is zero, so full ink must
    /// come out at zero — and turning compensation off must leave it where the profile put
    /// it. Both directions matter: §8.6.5.9 lets a document demand either.
    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    fn black_point_compensation_aligns_the_darkest_colour_the_profile_reaches() {
        let dark = [
            (0.096_42 * 32768.0) as u16,
            3277,
            (0.082_49 * 32768.0) as u16,
        ];
        let white = [
            (0.964_2 * 32768.0) as u16,
            32768,
            (0.824_9 * 32768.0) as u16,
        ];
        // Grid point one is full ink here, so the darkest the profile reaches is `dark`.
        let clut = [white[0], white[1], white[2], dark[0], dark[1], dark[2]];
        let profile = Profile::parse(&lut16_profile(*b"GRAY", *b"XYZ ", &clut, 3))
            .expect("the assembled profile parses");

        assert_eq!(
            bytes(profile.to_rgb(&[1.0])),
            (0, 0, 0),
            "compensation must bring the profile's darkest colour to the display's"
        );
        let (r, g, b) = bytes(profile.to_rgb_with(&[1.0], Rendering::without_black_point()));
        assert!(
            r > 80 && g > 80 && b > 80,
            "without compensation the same colour stays the grey the profile describes, \
             got {r},{g},{b}"
        );
    }

    /// The darkest colour a profile reaches is at the end of the range its *space* darkens
    /// towards, and for `RGB` that is zero rather than one.
    ///
    /// The same fixture as the test above with its two grid points swapped, which is what an
    /// additive space writes: nothing in is black and everything in is white. ISO/CD 18619
    /// (2013) section 4.2.2.2 states both ends as the vertex set and lets the lightness
    /// decide, so compensation must find the *zero* end here and leave full input where the
    /// profile put it. `2268885.pdf` in the crawl is a floor plan drawn as its own negative
    /// for the want of that (ADR 0451).
    ///
    /// **The mid-tone is the assertion that discriminates**, and the two ends are not: the
    /// draft's clamp at L\* = 50 bounds what a wrongly chosen vertex can do, so taking the
    /// white end as black still maps the profile's white to white and its darkest colour
    /// below zero. What it does instead is darken everything between them — a half-input
    /// whose relative luminance is 0.55 comes back at 1.225 78 × 0.55 − 0.225 78 = 0.448 4,
    /// which is 178.6 of 255 on the screen where the right vertex gives 187.5: nine levels. The
    /// right vertex's value is the compensated one: the half-input's Y of 0.55 has the profile's
    /// own black Y of 0.1 taken out and the span 0.9 divided in, (0.55 − 0.1) / 0.9 = 0.5, which
    /// the sRGB transfer function writes as 187.5. Without compensation the same input would be
    /// 195.7, which is eight levels above that and not the quantity asserted.
    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    fn an_additive_profiles_black_is_the_zero_end_of_its_range() {
        let dark = [
            (0.096_42 * 32768.0) as u16,
            3277,
            (0.082_49 * 32768.0) as u16,
        ];
        let white = [
            (0.964_2 * 32768.0) as u16,
            32768,
            (0.824_9 * 32768.0) as u16,
        ];
        // Grid point zero is the darkest this space reaches, which is how `RGB` and `GRAY`
        // are written and the opposite of the subtractive fixture above.
        let clut = [dark[0], dark[1], dark[2], white[0], white[1], white[2]];
        let profile = Profile::parse(&lut16_profile(*b"GRAY", *b"XYZ ", &clut, 3))
            .expect("the assembled profile parses");

        assert_eq!(
            bytes(profile.to_rgb(&[0.0])),
            (0, 0, 0),
            "compensation must bring the profile's darkest colour to the display's"
        );
        assert_eq!(
            bytes(profile.to_rgb(&[1.0])),
            (255, 255, 255),
            "and must leave the profile's white where it is rather than stretching onto it"
        );
        let (r, g, b) = bytes(profile.to_rgb(&[0.5]));
        assert!(
            (187..=188).contains(&r) && r.abs_diff(g) <= 2 && g.abs_diff(b) <= 2,
            "a half-input is the compensated mid-tone, 187.5 of 255 (the wrong vertex gives \
             178.6 and no compensation 195.7), got {r},{g},{b}"
        );
    }

    /// A real press profile's patches are what its own tables give, evaluated independently.
    ///
    /// The expected values are derived, not observed: `tools/cmyk-profile-derivation.py`
    /// evaluates this profile from the standards alone, in double precision — ICC.1's `lut8Type`
    /// (input tables, the four-dimensional table interpolated over its sixteen corners, output
    /// tables) under the colorimetric intent's `A2B1`, the PCS's 8-bit Lab encoding to D50 XYZ by
    /// its Annex A, ISO/CD 18619 (2013) section 4.2.3's black for an output-capable CMYK source
    /// (Lab black through `B2A0`, then `A2B1`) with sections 4.2.6 and 4.2.7's scale and offset,
    /// ICC.1 Annex E.3's Bradford adaptation to D65, and IEC 61966-2-1's primaries and encoding.
    /// A profile with curves, an eleven-point grid and four input channels exercises far more of
    /// the format than anything hand-assembled, and the script is the second reading of it.
    ///
    /// **No tolerance but one.** Every channel is asserted exactly, except the black patch's red,
    /// whose derived value is 27.509 of 255 — 0.009 above a rounding boundary, closer than this
    /// evaluator's single precision and its folded adaptation-and-primaries matrix (held to 1e-3
    /// by `a_folded_matrix_equals_adapting_then_converting`) can place it. Its 27 or 28 is
    /// therefore one level either way of a value the standards state, and the bound says so
    /// (ADR 6280).
    #[test]
    fn a_real_cmyk_profile_is_what_its_own_tables_give() {
        let Some(data) = corpus_cmyk_profile() else {
            println!("skipped: the pdf.js submodule is not checked out");
            return;
        };
        let profile = Profile::parse(&data).expect("a real CMYK profile parses");
        assert_eq!(profile.channels(), 4);

        // patch, derived by tools/cmyk-profile-derivation.py, tolerance per channel
        let cases = [
            ([0.0, 0.0, 0.0, 0.0], (255, 255, 255), [0, 0, 0]),
            ([1.0, 0.0, 0.0, 0.0], (0, 158, 226), [0, 0, 0]),
            ([0.0, 1.0, 0.0, 0.0], (229, 0, 126), [0, 0, 0]),
            ([0.0, 0.0, 1.0, 0.0], (255, 237, 0), [0, 0, 0]),
            ([0.5, 0.0, 0.0, 0.0], (130, 207, 245), [0, 0, 0]),
            // 27.509, 26.684, 24.405 before rounding.
            ([0.0, 0.0, 0.0, 1.0], (28, 27, 24), [1, 0, 0]),
            ([1.0, 1.0, 1.0, 1.0], (0, 0, 0), [0, 0, 0]),
        ];
        for (input, expected, tolerance) in cases {
            let got = bytes(profile.to_rgb(&input));
            let away = [
                got.0.abs_diff(expected.0),
                got.1.abs_diff(expected.1),
                got.2.abs_diff(expected.2),
            ];
            assert!(
                away.iter()
                    .zip(tolerance)
                    .all(|(away, bound)| *away <= bound),
                "{input:?}: got {got:?}, the profile's own tables give {expected:?}"
            );
        }
    }

    /// ISO/CD 18619 (2013) section 4.2.2.2 states **four** vertices for a CMYK profile, and
    /// the two extra ones are not a formality.
    ///
    /// The fixture is ink-limited: its black ink alone reaches a twentieth of the white point
    /// and its four inks together only three tenths, which is what flooding paper does. A walk
    /// over the paper and full-ink corners alone finds 0.30 and calls that the darkest colour
    /// the space describes; the draft's set finds 0.05.
    ///
    /// Derived, not observed: L\* = 116 x f(Y) - 16 with f the cube root above the CIE break
    /// point, so 0.05 gives 116 x 0.368 40 - 16 = 26.73 and 0.30 gives 116 x 0.669 43 - 16 =
    /// 61.65, which section 4.2.3 would then cut to 50. Eight of one and thirty-five of the
    /// other, on the one number section 4.2.6 maps with.
    #[test]
    fn a_cmyk_profiles_black_is_found_over_all_four_of_the_clauses_vertices() {
        let profile = Profile::parse(&ink_limited_cmyk_profile()).expect("the fixture parses");
        let black = profile
            .black_of(profile.route(A2b::Colorimetric))
            .expect("a CMYK profile has a darkest colour");
        assert!(
            (black - 26.73).abs() < 0.05,
            "the black ink alone is the darkest vertex: L* {black} against 26.73"
        );
    }

    /// Section 4.2.3 sends an *output-capable* CMYK source through its perceptual "from CIE"
    /// transform instead of walking its device corners, and the two answers differ.
    ///
    /// The fixture's "from CIE" table answers the connection space's black with the three
    /// chromatic inks at full and no black ink, which its own "to CIE" table evaluates as
    /// paper white — a contradiction between a profile's two tables, and what the clamp at
    /// L\* = 50 is for. The vertex walk over the same profile would find its full-ink corner
    /// at a tenth of the white point, L\* = 116 x 0.464 16 - 16 = 37.84. So the branch is
    /// visible in the number: 50 where it was taken, 37.84 where it was not.
    ///
    /// **This is the branch that closes ADR 0510's eleven levels** — see ADR 1253 — and the
    /// pair of fixtures here is what holds it, since the profiles that demonstrated it are a
    /// renderer's own and are not this project's to carry.
    #[test]
    fn an_output_capable_cmyk_source_takes_its_black_through_the_perceptual_table() {
        let capable = Profile::parse(&two_way_cmyk_profile()).expect("parses");
        let walked = Profile::parse(&one_way_cmyk_profile()).expect("parses");
        let black_of = |profile: &Profile| {
            profile
                .black_of(profile.route(A2b::Colorimetric))
                .expect("a CMYK profile has a darkest colour")
        };
        assert!(
            (black_of(&capable) - 50.0).abs() < 1e-3,
            "the perceptual table's answer, cut to the clause's maximum: {}",
            black_of(&capable)
        );
        assert!(
            (black_of(&walked) - 37.84).abs() < 0.05,
            "the same tables without a from-CIE one walk the vertices: {}",
            black_of(&walked)
        );
    }

    /// Section 4.2.6's mapping is one scale and one offset towards the connection space's
    /// white, and section 4.2.7 applies it to all three components alike.
    ///
    /// Computed from the draft's formulas rather than read off this code. For L\* = 37.84 the
    /// relative luminance is ((37.84 + 16) / 116)³ = 0.100 0, the destination's is zero
    /// because the display's profile reaches XYZ (0, 0, 0) at device (0, 0, 0), so the scale
    /// is (1 - 0) / (1 - 0.100 0) = 1.111 1 and the offset is (1 - 1.111 1) x W =
    /// -0.111 1 x W. White is fixed by construction — 1.111 1 x W - 0.111 1 x W = W — and the
    /// source's black lands on zero: 1.111 1 x 0.1 x W - 0.111 1 x W = 0.
    #[test]
    fn the_compensation_is_one_scale_and_an_offset_towards_the_connection_spaces_white() {
        let (scale, offset) = super::compensation(37.84);
        assert!((scale - 1.1111).abs() < 1e-3, "scale {scale}");
        for (axis, (shift, white)) in offset.into_iter().zip(WHITE).enumerate() {
            assert!(
                (shift + 0.1111 * white).abs() < 1e-3,
                "offset {axis}: {shift} against {}",
                -0.1111 * white
            );
            let fixed = scale.mul_add(white, shift);
            assert!((fixed - white).abs() < 1e-4, "white stays put: {fixed}");
            let black = scale.mul_add(0.1 * white, shift);
            assert!(
                black.abs() < 1e-4,
                "the source's black lands on zero: {black}"
            );
        }
        // A profile whose black already is the connection space's is not compensated at all,
        // which section 4.2.6 gives without a branch of its own.
        let (scale, offset) = super::compensation(0.0);
        assert!((scale - 1.0).abs() < 1e-6, "no range to align: {scale}");
        assert!(offset.iter().all(|shift| shift.abs() < 1e-6), "{offset:?}");
    }

    /// The lightness a black point is cut to is the draft's, and it is what keeps section
    /// 4.2.6's division away from its pole.
    ///
    /// Section 4.2.3 caps `SourceBlackPoint`'s L\* at 50, whose relative luminance is
    /// ((50 + 16) / 116)³ = 0.184 19; the largest scale factor any profile can ask for is
    /// therefore 1 / (1 - 0.184 19) = 1.225 8. A profile reporting a lighter black than that
    /// is not refused, as this crate used to refuse one — it is cut, and the cut is bounded.
    #[test]
    fn a_black_point_lighter_than_the_clause_permits_is_cut_to_it() {
        let (scale, _) = super::compensation(super::MAX_BLACK_LIGHTNESS);
        assert!(
            (scale - 1.2258).abs() < 1e-3,
            "the largest scale there is: {scale}"
        );
        assert!(
            (super::pcs_luminance(super::MAX_BLACK_LIGHTNESS) - 0.18419).abs() < 1e-4,
            "((50 + 16) / 116)^3"
        );
        // And the linear segment below the CIE break point, which the draft writes as a
        // division by 8 rather than as a cube: L* = 8 is 8 x (24 / 116)³ / 8 = 0.008 856.
        assert!(
            (super::pcs_luminance(8.0) - 0.008_856).abs() < 1e-5,
            "the break point joins: {}",
            super::pcs_luminance(8.0)
        );
        assert!(
            (super::pcs_luminance(8.0) - super::pcs_luminance(8.000_1)).abs() < 1e-5,
            "and the two segments agree across it"
        );
    }

    /// The profile's own inks must differ from the generic fallback, or applying it
    /// achieved nothing.
    #[test]
    fn applying_a_profile_changes_the_answer() {
        let Some(data) = corpus_cmyk_profile() else {
            return;
        };
        let profile = Profile::parse(&data).expect("parses");
        let generic = crate::colour::ColourSpace::Cmyk.to_rgb(&[1.0, 0.0, 0.0, 0.0]);
        let managed = profile.to_rgb(&[1.0, 0.0, 0.0, 0.0]);
        assert_ne!(
            bytes(generic),
            bytes(managed),
            "this profile's cyan differs from the generic one, so the two must not agree"
        );
    }

    /// The two encodings written beside each other are inverses.
    #[test]
    fn an_encoding_round_trips_through_its_inverse() {
        for encoding in [Encoding::Xyz, Encoding::Lab, Encoding::LabLegacy] {
            for values in [[0.0, 0.0, 0.0], [0.5, 0.25, 0.75], [1.0, 1.0, 1.0]] {
                let back = encoding.encode(encoding.decode(values));
                for (got, want) in back.iter().zip(values) {
                    assert!(
                        (got - want).abs() < 1e-5,
                        "{encoding:?}: {values:?} came back as {back:?}"
                    );
                }
            }
        }
    }

    /// §8.6.5.5's "from CIE" information is read, and it states the device colour of a
    /// connection-space colour.
    ///
    /// The table's corners state `1 − input` on the three chromatic inks and no black, over
    /// the table's own input encoding — XYZ with 1.0 at `0x8000`, so a connection-space value
    /// `v` is the input `v × 32768 ÷ 65535` — and trilinear interpolation of an affine rule is
    /// the rule. So the expected inks are that arithmetic on the XYZ handed in, and nothing
    /// this module computes goes into them.
    #[test]
    fn a_from_cie_table_states_the_device_colour_of_a_connection_space_colour() {
        let profile = Profile::parse(&two_way_cmyk_profile()).expect("parses");
        assert!(profile.is_bidirectional());

        let xyz = [0.482_1, 0.5, 0.412_45];
        let inks = profile
            .to_device(xyz, Rendering::without_black_point())
            .expect("a from-CIE table");
        let want = [
            1.0 - 0.482_1 * 32768.0 / 65535.0,
            1.0 - 0.5 * 32768.0 / 65535.0,
            1.0 - 0.412_45 * 32768.0 / 65535.0,
            0.0,
        ];
        for (axis, (got, want)) in inks.iter().zip(want).enumerate() {
            assert!(
                (got - want).abs() < 1e-4,
                "ink {axis}: {got} where the table states {want} ({inks:?})"
            );
        }
    }

    /// A profile stating no such table is not bi-directional, and keeps everything it had.
    #[test]
    fn a_profile_without_a_from_cie_table_is_not_bidirectional() {
        let profile = Profile::parse(&one_way_cmyk_profile()).expect("parses");
        assert!(!profile.is_bidirectional());
        assert!(
            profile
                .to_device([0.5, 0.5, 0.5], Rendering::without_black_point())
                .is_none()
        );
        // The "to CIE" half is untouched: black point compensation still finds the press's
        // black at a tenth of white and stretches it to the display's.
        assert_eq!(bytes(profile.to_rgb(&[0.0, 0.0, 0.0, 1.0])), (0, 0, 0));
    }

    /// ISO 32000-2 §11.7.5.3: "The rendering intent influences the conversion from a CIE-based
    /// colour space to a target colour space, taking into account the target space's colour
    /// gamut". An ICC conversion's gamut mapping is the destination's `B2A` table, one per intent
    /// (§8.6.5.8's intents "have been chosen to correspond to those defined by the International
    /// Color Consortium"), so each intent comes back in its own table's ink, and an intent whose
    /// table the profile does not state takes the colorimetric one (ADR 2757).
    #[test]
    fn the_intent_selects_the_from_cie_table_a_colour_enters_by() {
        let profile = Profile::parse(&intent_tables_cmyk_profile()).expect("parses");
        let grey = [0.4f32, 0.4, 0.4];
        let ink_of = |transform| {
            let device = profile
                .to_device(grey, Rendering::new(transform, false))
                .expect("a from-CIE table");
            let inks = [device[0], device[1], device[2], device[3]];
            inks.iter()
                .position(|&ink| (ink - 0.2).abs() < 1e-3)
                .unwrap_or_else(|| panic!("one ink at a fifth: {inks:?}"))
        };
        assert_eq!(ink_of(A2b::Perceptual), 0, "Perceptual is B2A0's cyan");
        assert_eq!(
            ink_of(A2b::Colorimetric),
            1,
            "RelativeColorimetric is B2A1's magenta"
        );
        assert_eq!(
            ink_of(A2b::Absolute),
            1,
            "AbsoluteColorimetric is B2A1's too"
        );
        assert_eq!(ink_of(A2b::Saturation), 2, "Saturation is B2A2's yellow");

        // A profile that states only `B2A1` answers every intent with it, as §8.6.5.8 disposes
        // of an intent a processor cannot honour.
        let colorimetric_only = Profile::parse(&profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"B2A1", mft2_tag(3, 4, &complement_clut())),
            ],
        ))
        .expect("parses");
        let colorimetric = colorimetric_only
            .to_device(grey, Rendering::new(A2b::Colorimetric, false))
            .expect("a from-CIE table");
        for transform in [A2b::Perceptual, A2b::Saturation] {
            assert_eq!(
                colorimetric_only.to_device(grey, Rendering::new(transform, false)),
                Some(colorimetric),
                "{transform:?} falls back to B2A1"
            );
        }
    }

    /// The conversion in undoes the black point compensation the conversion out applied, so
    /// the two are inverses in the same sense whichever way §8.6.5.9's flag is set.
    #[test]
    fn the_conversion_in_undoes_the_compensation_the_conversion_out_applied() {
        let profile = Profile::parse(&two_way_cmyk_profile()).expect("parses");
        for inks in [
            [0.0f32, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.5],
            [0.3, 0.2, 0.1, 0.7],
        ] {
            let compensated = profile
                .to_device(
                    profile.to_xyz_with(&inks, Rendering::compensating()),
                    Rendering::compensating(),
                )
                .expect("a from-CIE table");
            let plain = profile
                .to_device(
                    profile.to_xyz_with(&inks, Rendering::without_black_point()),
                    Rendering::without_black_point(),
                )
                .expect("a from-CIE table");
            for (axis, (got, want)) in compensated.iter().zip(plain).enumerate() {
                assert!(
                    (got - want).abs() < 1e-4,
                    "ink {axis} of {inks:?}: {got} compensated against {want} plain"
                );
            }
        }
        // And the test discriminates: a compensated XYZ read *without* undoing the stretch is
        // a different colour, by the whole of the range the stretch aligned.
        let inks = [0.0f32, 0.0, 0.0, 0.5];
        let mixed = profile
            .to_device(
                profile.to_xyz_with(&inks, Rendering::compensating()),
                Rendering::without_black_point(),
            )
            .expect("a from-CIE table");
        let plain = profile
            .to_device(
                profile.to_xyz_with(&inks, Rendering::without_black_point()),
                Rendering::without_black_point(),
            )
            .expect("a from-CIE table");
        assert!(
            (mixed[1] - plain[1]).abs() > 0.02,
            "the stretch moves a mid grey: {mixed:?} against {plain:?}"
        );
    }

    /// A press keeps a clone of the profile it converts in, and that clone holds the alternate
    /// tables an intent has parsed: what a press is charged for it covers them, whichever intent
    /// has drawn (ISO 32000-2 §8.6.5.5; ADR 2532).
    ///
    /// The profile states `A2B1`, `A2B0` and `B2A1` of nine grid points a side; `A2B0` is parsed
    /// by drawing in it, and the charge is at least every table the profile then holds.
    #[test]
    fn a_two_way_profile_is_charged_at_least_what_the_perceptual_table_adds_to_its_clone() {
        let side = 9usize;
        let samples = vec![0x4000u16; side.pow(4) * 3];
        let profile = Profile::parse(&profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_grid_tag(4, 3, side, &samples)),
                (*b"A2B0", mft2_grid_tag(4, 3, side, &samples)),
                (*b"B2A1", mft2_tag(3, 4, &complement_clut())),
            ],
        ))
        .expect("parses");
        assert!(profile.is_bidirectional());
        let before = profile.owned_bytes();
        let _ = profile.to_rgb_with(
            &[0.1, 0.2, 0.3, 0.4],
            Rendering::new(A2b::Perceptual, false),
        );
        assert_eq!(
            profile.owned_bytes(),
            before,
            "the charge is a function of the profile, not of what has drawn in it"
        );
        let parsed = profile
            .perceptual
            .route
            .get()
            .and_then(Option::as_ref)
            .expect("drawing in the perceptual intent parsed `A2B0`");
        let Transform::Lut(perceptual) = &parsed.transform else {
            panic!("a table profile parses to a table");
        };
        let colorimetric_table = match &profile.colorimetric.transform {
            Transform::Lut(lut) => lut.owned_bytes(),
            _ => panic!("a table profile"),
        };
        let held = colorimetric_table
            + perceptual.owned_bytes()
            + profile.inverse.as_ref().map_or(0, |lut| lut.owned_bytes())
            + profile.perceptual.tag.as_ref().map_or(0, |tag| tag.len());
        assert!(
            before >= held,
            "{before} charged against {held} held by the clone"
        );
        assert!(
            before >= 2 * side.pow(4) * 3 * size_of::<f32>(),
            "two grids of {side} points a side are charged whole"
        );
    }

    /// A sixteen-bit table over a Lab connection space reads the legacy encoding on its
    /// input — `L* = 100` at `0xFF00` — exactly as [`Encoding::decode`] reads it on an output.
    #[test]
    fn a_legacy_lab_from_cie_table_reads_its_input_as_the_legacy_encoding() {
        let profile = Profile::parse(&profile_of(
            *b"CMYK",
            *b"Lab ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &[0x8000u16; 48])),
                (*b"B2A1", mft2_tag(3, 4, &complement_clut())),
            ],
        ))
        .expect("parses");
        let inks = profile
            .to_device(
                crate::colour::lab_to_xyz(50.0, 0.0, 0.0),
                Rendering::without_black_point(),
            )
            .expect("a from-CIE table");
        let scale = 65280.0 / 65535.0;
        let want = [
            1.0 - 0.5 * scale,
            1.0 - 128.0 / 255.0 * scale,
            1.0 - 128.0 / 255.0 * scale,
            0.0,
        ];
        for (axis, (got, want)) in inks.iter().zip(want).enumerate() {
            assert!(
                (got - want).abs() < 1e-3,
                "ink {axis}: {got} where the legacy encoding states {want} ({inks:?})"
            );
        }
    }

    /// A v4 `mBA ` tag runs its B curves, matrix and M curves before its table, in that order.
    ///
    /// Without a matrix the corner rule reads the v4 Lab encoding straight — `L* = 50` is
    /// `0.5`, `a* = b* = 0` is `128 ÷ 255` — and with one whose offsets add a tenth to the
    /// first channel, that channel's input is `0.6`.
    #[test]
    fn a_v4_from_cie_table_runs_its_matrix_before_its_table() {
        let expect = |matrix: Option<[f32; 12]>, first: f32| {
            let profile = Profile::parse(&profile_of(
                *b"CMYK",
                *b"Lab ",
                4,
                &[
                    (*b"A2B1", mft2_tag(4, 3, &[0x8000u16; 48])),
                    (*b"B2A1", mba_tag(4, &complement_clut(), matrix)),
                ],
            ))
            .expect("parses");
            let inks = profile
                .to_device(
                    crate::colour::lab_to_xyz(50.0, 0.0, 0.0),
                    Rendering::without_black_point(),
                )
                .expect("a from-CIE table");
            let want = [1.0 - first, 1.0 - 128.0 / 255.0, 1.0 - 128.0 / 255.0, 0.0];
            for (axis, (got, want)) in inks.iter().zip(want).enumerate() {
                assert!(
                    (got - want).abs() < 1e-3,
                    "ink {axis} with matrix {matrix:?}: {got} where the table states {want}"
                );
            }
        };
        expect(None, 0.5);
        expect(
            Some([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.0]),
            0.6,
        );
    }

    /// A "to CIE" table is still read from a profile whose "from CIE" one cannot be.
    #[test]
    fn an_unreadable_from_cie_table_costs_the_profile_nothing_it_had() {
        let profile = Profile::parse(&profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"B2A1", b"junk".to_vec()),
            ],
        ))
        .expect("the to-CIE half parses on its own");
        assert!(!profile.is_bidirectional());
        assert_eq!(
            bytes(profile.to_rgb(&[0.0, 0.0, 0.0, 0.0])),
            (255, 255, 255)
        );
    }

    /// Garbage must be refused rather than parsed into nonsense.
    #[test]
    fn a_profile_that_is_not_one_is_refused() {
        assert!(Profile::parse(&[]).is_none());
        assert!(Profile::parse(&[0u8; 256]).is_none(), "no acsp signature");
        // A valid signature with a truncated tag table.
        let mut damaged = vec![0u8; 200];
        damaged[36..40].copy_from_slice(b"acsp");
        damaged[16..20].copy_from_slice(b"CMYK");
        damaged[20..24].copy_from_slice(b"Lab ");
        damaged[128..132].copy_from_slice(&999u32.to_be_bytes());
        assert!(Profile::parse(&damaged).is_none());
    }

    /// No bound in this module cuts the RGB profile this program ships.
    ///
    /// **The first of ADR 0971's four measured-but-unasserted census rows.** This module is the
    /// only reader of `data/icc/`, so the question ADR 0963 asks — does a datum this binary
    /// already carries exceed a compiled-in constant? — is arithmetic with no document in it. The
    /// measurement was written into that ADR and nothing failed when it went stale; this is the
    /// walk. The CMYK profile beside it is walked by
    /// [`no_bound_in_this_module_cuts_the_shipped_cmyk_profile`], which is where the lookup-table
    /// bounds this one cannot reach are measured.
    ///
    /// What the bounds are against, measured off `data/icc/sRGB2014.icc` itself: 3 024 bytes
    /// against [`MAX_PROFILE`]'s 16 MiB, a tag table of 16 entries against [`MAX_TAGS`]'s 1 024,
    /// and text tags of 45 and 8 characters against [`MAX_TAG_TEXT`]'s 4 096; the largest thing
    /// the file asks to be read at all is `bTRC`'s 2 060-byte tone curve. Clear by three orders
    /// of magnitude, which is not the point: the point is that a later edition of the ICC's own
    /// file crossing one of them would be read short in silence, because every one of these
    /// bounds answers `None` rather than reporting.
    ///
    /// **[`MAX_CLUT`], [`MAX_INPUTS`] and [`MAX_OUTPUTS`] are not asserted here and that is
    /// honest rather than an omission**: they bound a lookup table, and this profile is the
    /// matrix-and-curve form — `a_tag_table_is_searched_by_signature` asserts it carries no
    /// `A2B0` at all. A carried datum that never reaches a bound cannot say anything about it,
    /// which is what the CMYK profile's own walk is for.
    #[test]
    fn no_bound_in_this_module_cuts_the_shipped_profile() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");

        // The header's own size field, which is what `computed_id` hashes and what a bound
        // above the file's length would let through while the parse read less.
        let stated = usize::try_from(super::u32_at(bytes, 0).expect("a header")).expect("fits");
        assert_eq!(stated, bytes.len(), "the header describes the whole file");
        assert!(
            bytes.len() <= super::MAX_PROFILE,
            "the shipped profile is {} bytes against MAX_PROFILE's {}",
            bytes.len(),
            super::MAX_PROFILE
        );

        let tags = usize::try_from(super::u32_at(bytes, 128).expect("a tag table")).expect("fits");
        assert!(
            tags <= super::MAX_TAGS,
            "the shipped profile states {tags} tags against MAX_TAGS' {}",
            super::MAX_TAGS
        );
        assert!(tags > 0, "a profile with no tags would assert nothing here");

        // The second half, and it is what makes this a gate rather than a count: each bound is
        // followed through to the value it guards, so a bound raised only far enough to stop a
        // `None` while the read still lost the tail fails here. Both strings are the file's own.
        let read = Identification::read(bytes).expect("the shipped profile is a profile");
        assert_eq!(read.description.as_deref(), Some("sRGB2014"));
        assert_eq!(
            read.copyright.as_deref(),
            Some("Copyright International Color Consortium, 2015")
        );
        // **`MAX_TAG_TEXT` has no margin assertion of its own, deliberately**: a text longer
        // than it makes `ascii_text` and `multi_localized` answer `None`, so the two assertions
        // above are what fire and a `text.len() <= MAX_TAG_TEXT` beside them could never fail.
        // What is measured instead is the file's own tag table — every tag lies inside the
        // profile, and the widest of them is `bTRC`'s 2 060-byte `curv`, a tone curve rather
        // than text and so not this bound's business. It is the largest single thing the shipped
        // profile asks any reader here to hold.
        let mut widest = 0usize;
        for index in 0..tags {
            let at = 132usize
                .checked_add(index.checked_mul(12).expect("16 entries"))
                .expect("a small offset");
            let offset = usize::try_from(
                super::u32_at(bytes, at.checked_add(4).expect("fits")).expect("an offset"),
            )
            .expect("fits");
            let length = usize::try_from(
                super::u32_at(bytes, at.checked_add(8).expect("fits")).expect("a length"),
            )
            .expect("fits");
            assert!(
                offset
                    .checked_add(length)
                    .is_some_and(|end| end <= bytes.len()),
                "tag {index} claims bytes {offset}..{} of a {}-byte profile",
                offset.saturating_add(length),
                bytes.len()
            );
            widest = widest.max(length);
        }
        assert_eq!(widest, 2060, "the widest tag the shipped profile carries");
        assert!(
            Profile::parse(bytes).is_some(),
            "and the whole profile builds a transform"
        );
    }

    /// No bound in this module cuts the CMYK profile this program ships either.
    ///
    /// The sibling above walks the matrix-and-curve form; this walks the **lookup-table** form,
    /// which is where [`MAX_CLUT`], [`MAX_INPUTS`] and [`MAX_OUTPUTS`] are reached at all. What
    /// the bounds are against, measured off `data/icc/GRACoL2006_Coated1v2.icc` itself: 2 747 956
    /// bytes against [`MAX_PROFILE`]'s 16 MiB, a tag table of 12 entries against [`MAX_TAGS`]'s
    /// 1 024, `A2B0`'s four input channels and `B2A0`'s four output channels against
    /// [`MAX_INPUTS`]' 15 and [`MAX_OUTPUTS`]' 4, and `A2B0`'s 17-per-side grid over four inputs
    /// — 250 563 table entries — against [`MAX_CLUT`]'s 4 Mi. `MAX_OUTPUTS` is the one with no
    /// headroom, which is the fact worth having asserted rather than assumed: a four-colourant
    /// device is exactly what it is sized for.
    #[test]
    fn no_bound_in_this_module_cuts_the_shipped_cmyk_profile() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/GRACoL2006_Coated1v2.icc");

        let stated = usize::try_from(super::u32_at(bytes, 0).expect("a header")).expect("fits");
        assert_eq!(stated, bytes.len(), "the header describes the whole file");
        assert!(
            bytes.len() <= super::MAX_PROFILE,
            "the shipped CMYK profile is {} bytes against MAX_PROFILE's {}",
            bytes.len(),
            super::MAX_PROFILE
        );

        let tags = usize::try_from(super::u32_at(bytes, 128).expect("a tag table")).expect("fits");
        assert!(
            tags <= super::MAX_TAGS,
            "the shipped CMYK profile states {tags} tags against MAX_TAGS' {}",
            super::MAX_TAGS
        );

        // The file's own strings, which is what makes this a gate on the *read* rather than a
        // count: a bound raised only far enough to stop a `None` while the read lost the tail
        // fails here. Both are what `data/icc/PROVENANCE.md` records by hand.
        let read = Identification::read(bytes).expect("the shipped CMYK profile is a profile");
        assert_eq!(
            read.description.as_deref(),
            Some("GRACoL2006_Coated1v2.icc")
        );
        assert!(
            read.copyright
                .as_deref()
                .is_some_and(|text| text.contains("IDEAlliance")),
            "the licence tag survives the read: {:?}",
            read.copyright
        );

        // The lookup tables the two bounds above cannot see, read out of the `mft2` tag headers:
        // byte 8 is the input channel count, byte 9 the output count, byte 10 the grid points
        // per side (ICC.1:1998-09 clause 6.5.6's lut16Type).
        let profile = Profile::parse(bytes).expect("the whole profile builds a transform");
        let mut widest_clut = 0usize;
        for signature in [*b"A2B0", *b"B2A0"] {
            let mut at = None;
            for index in 0..tags {
                let entry = 132usize
                    .checked_add(index.checked_mul(12).expect("12 entries"))
                    .expect("a small offset");
                if super::signature_at(bytes, entry) == Some(signature) {
                    at = usize::try_from(
                        super::u32_at(bytes, entry.checked_add(4).expect("fits"))
                            .expect("an offset"),
                    )
                    .ok();
                }
            }
            let at = at.expect("the tag table names it");
            let inputs = usize::from(bytes[at.checked_add(8).expect("fits")]);
            let outputs = usize::from(bytes[at.checked_add(9).expect("fits")]);
            let grid = usize::from(bytes[at.checked_add(10).expect("fits")]);
            assert!(
                inputs <= super::MAX_INPUTS,
                "{inputs} inputs against MAX_INPUTS' {}",
                super::MAX_INPUTS
            );
            assert!(
                outputs <= super::MAX_OUTPUTS,
                "{outputs} outputs against MAX_OUTPUTS' {}",
                super::MAX_OUTPUTS
            );
            let entries = grid
                .pow(u32::try_from(inputs).expect("four"))
                .checked_mul(outputs)
                .expect("a table this profile holds");
            widest_clut = widest_clut.max(entries);
        }
        assert_eq!(
            widest_clut, 250_563,
            "A2B0's table, 17 per side over four inputs to three outputs"
        );
        assert!(
            widest_clut <= super::MAX_CLUT,
            "{widest_clut} entries against MAX_CLUT's {}",
            super::MAX_CLUT
        );

        // And the transform it builds answers, which is what a bound cutting the tail would take
        // away in silence: zero in every colourant is the paper this profile describes, and its
        // connection-space Y is above the black the same transform gives full coverage.
        let paper = profile.to_xyz_with(&[0.0, 0.0, 0.0, 0.0], Rendering::compensating());
        let solid = profile.to_xyz_with(&[1.0, 1.0, 1.0, 1.0], Rendering::compensating());
        assert!(
            paper[1] > solid[1],
            "unprinted paper is lighter than full coverage: {paper:?} against {solid:?}"
        );
    }
    /// The paper a press profile states as its medium, in connection-space XYZ: a warm white
    /// well inside D50, so that reproducing it is a colour and not a rounding.
    const PAPER: [f32; 3] = [0.85, 0.88, 0.65];

    /// [`one_way_cmyk_profile`]'s press with a `wtpt` stating [`PAPER`].
    fn paper_press_profile() -> Vec<u8> {
        profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"wtpt", xyz_tag(PAPER)),
            ],
        )
    }

    fn assert_xyz(got: [f32; 3], want: [f32; 3], what: &str) {
        for (axis, (got, want)) in got.iter().zip(want).enumerate() {
            assert!(
                (got - want).abs() < 1e-3,
                "{what}: axis {axis} is {got} where {want} was expected ({got:?})"
            );
        }
    }

    /// ISO 32000-2 Table 69: under `AbsoluteColorimetric` "no correction shall be made for the
    /// output medium's white point (such as the colour of unprinted paper)". The table states
    /// media-relative colorimetry, so no ink is the connection space's white; ICC.1:2022 clause
    /// 6.3.2.2's Equations (4) to (6) scale that by the media white point, and the paper comes
    /// back. Under `RelativeColorimetric` the same no-ink is the display's white, which is Table
    /// 69's other row: the medium's white "can be reproduced on a printer by simply leaving the
    /// paper unmarked".
    #[test]
    fn an_absolute_intent_reproduces_the_mediums_white() {
        let profile = Profile::parse(&paper_press_profile()).expect("parses");
        let no_ink = [0.0f32; 4];
        assert_xyz(
            profile.to_xyz_with(&no_ink, Rendering::without_black_point()),
            WHITE,
            "relative: unprinted paper is the connection space's white",
        );
        assert_xyz(
            profile.to_xyz_with(&no_ink, Rendering::new(A2b::Absolute, false)),
            PAPER,
            "absolute: unprinted paper is the paper",
        );
        // Every colour scales by the same ratio, not only white: Equations (4) to (6) are
        // per-axis multiplications of the whole transform's output.
        let half = [0.0f32, 0.0, 0.0, 0.5];
        let relative = profile.to_xyz_with(&half, Rendering::without_black_point());
        let absolute = profile.to_xyz_with(&half, Rendering::new(A2b::Absolute, false));
        let want = [
            relative[0] * PAPER[0] / WHITE[0],
            relative[1] * PAPER[1] / WHITE[1],
            relative[2] * PAPER[2] / WHITE[2],
        ];
        assert_xyz(
            absolute,
            want,
            "absolute: a half-ink grey scales by the same ratio",
        );
    }

    /// §8.6.5.9:
    ///
    /// > If the current render intent of an object is AbsColorimetric then the value of
    /// > UseBlackPtComp shall be treated as OFF .
    ///
    /// The type refuses the combination, so a caller asking for both gets the clause's answer.
    #[test]
    fn an_absolute_rendering_cannot_compensate() {
        assert!(!Rendering::new(A2b::Absolute, true).black_point());
        assert!(Rendering::new(A2b::Colorimetric, true).black_point());
        assert_eq!(
            Rendering::new(A2b::Absolute, true),
            Rendering::new(A2b::Absolute, false)
        );
    }

    /// ICC.1:2022 clause 9.2.36: "For displays, the values specified shall be those of the PCS
    /// illuminant." A display profile's `wtpt` is therefore the standard's value and not the
    /// tag's — this one states its monitor's D65, as the 1998 sRGB profile does — so its
    /// absolute intent is its relative one.
    #[test]
    fn a_display_profiles_media_white_is_the_connection_spaces() {
        let mut bytes = profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"wtpt", xyz_tag([0.950_5, 1.0, 1.089_1])),
            ],
        );
        bytes[12..16].copy_from_slice(b"mntr");
        let profile = Profile::parse(&bytes).expect("parses");
        let no_ink = [0.0f32; 4];
        assert_xyz(
            profile.to_xyz_with(&no_ink, Rendering::new(A2b::Absolute, false)),
            WHITE,
            "a display's medium is the connection space's white",
        );
    }

    /// A profile that states no `wtpt` has given the derivation nothing to scale by, and the
    /// absolute intent is the relative one rather than a guessed paper.
    #[test]
    fn a_profile_without_a_media_white_point_keeps_the_relative_answer() {
        let profile = Profile::parse(&one_way_cmyk_profile()).expect("parses");
        let inks = [0.2f32, 0.1, 0.0, 0.3];
        assert_xyz(
            profile.to_xyz_with(&inks, Rendering::new(A2b::Absolute, false)),
            profile.to_xyz_with(&inks, Rendering::without_black_point()),
            "no tag, no scaling",
        );
    }

    /// The conversion in undoes the media white the conversion out applied — Equations (1) to
    /// (3) against (4) to (6) — so a press's colour taken out under the absolute intent and
    /// brought back in lands where it started, as it does under the relative one.
    #[test]
    fn the_conversion_in_undoes_the_media_white_the_conversion_out_applied() {
        let bytes = profile_of(
            *b"CMYK",
            *b"XYZ ",
            2,
            &[
                (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
                (*b"B2A1", mft2_tag(3, 4, &complement_clut())),
                (*b"wtpt", xyz_tag(PAPER)),
            ],
        );
        let profile = Profile::parse(&bytes).expect("parses");
        let absolute = Rendering::new(A2b::Absolute, false);
        let relative = Rendering::without_black_point();
        for inks in [[0.0f32, 0.0, 0.0, 0.0], [0.3, 0.2, 0.1, 0.7]] {
            let round_absolute = profile
                .to_device(profile.to_xyz_with(&inks, absolute), absolute)
                .expect("a from-CIE table");
            let round_relative = profile
                .to_device(profile.to_xyz_with(&inks, relative), relative)
                .expect("a from-CIE table");
            for (axis, (got, want)) in round_absolute.iter().zip(round_relative).enumerate() {
                assert!(
                    (got - want).abs() < 1e-4,
                    "ink {axis} of {inks:?}: {got} absolute against {want} relative"
                );
            }
        }
        // And the test discriminates: an absolute XYZ read *without* undoing the scaling is a
        // different ink, by the paper's distance from the connection space's white.
        let xyz = profile.to_xyz_with(&[0.0, 0.0, 0.0, 0.0], absolute);
        let mixed = profile.to_device(xyz, relative).expect("a from-CIE table");
        let plain = profile.to_device(xyz, absolute).expect("a from-CIE table");
        assert!(
            (mixed[2] - plain[2]).abs() > 0.05,
            "the paper moves the yellow ink: {mixed:?} against {plain:?}"
        );
    }

    /// A `'Lab '` data colour space profile: three inputs, three outputs, two grid points an
    /// axis, whose output depends on the first axis alone.
    ///
    /// `L*` at the bottom of its range is the connection space's black and at the top is its
    /// white; `a*` and `b*` reach the table and do not move it, which is what makes the
    /// fixture's only variable the one ISO 32000-2 §8.6.5.5 Table 68 gives a range other than
    /// the unit interval.
    #[expect(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        clippy::cast_possible_truncation,
        reason = "test fixture: the constants are written as the fixed-point values the tag \
                  encodes, and the table's extent is eight corners"
    )]
    fn lab_data_profile() -> Vec<u8> {
        // D50 white in the `u1Fixed15` encoding a lookup table's XYZ output uses: `0x8000` is
        // 1.0, so 0.9642 and 0.8249 are 31596 and 27030.
        let white: [u16; 3] = [31596, 32768, 27030];
        let mut clut = vec![0u16; 8 * 3];
        for corner in 4..8 {
            clut[corner * 3..corner * 3 + 3].copy_from_slice(&white);
        }

        let mut header = vec![0u8; 128];
        header[8] = 2;
        header[16..20].copy_from_slice(b"Lab ");
        header[20..24].copy_from_slice(b"XYZ ");
        header[36..40].copy_from_slice(b"acsp");

        let mut tag = Vec::new();
        tag.extend_from_slice(b"mft2");
        tag.extend_from_slice(&[0; 4]);
        tag.extend_from_slice(&[3, 3, 2, 0]); // three in, three out, two grid points
        for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag.extend_from_slice(&2u16.to_be_bytes());
        tag.extend_from_slice(&2u16.to_be_bytes());
        for _ in 0..3 {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }
        for value in &clut {
            tag.extend_from_slice(&value.to_be_bytes());
        }
        for _ in 0..3 {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }

        let mut out = header;
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(b"A2B1");
        out.extend_from_slice(&144u32.to_be_bytes());
        out.extend_from_slice(&(tag.len() as u32).to_be_bytes());
        out.extend_from_slice(&tag);
        out
    }

    /// ISO 32000-2 §11.3.4 keeps lightness and chromaticity out of the blending colour spaces, and
    /// a profile whose data are `L*`, `a*` and `b*` holds nothing else, however capable it is of
    /// both directions. Its red, green and blue twin of the same tables is a blending space.
    #[test]
    fn a_lab_profile_is_no_blending_space() {
        let mut lab = lab_data_profile();
        // The one tag again as `B2A1`: a header, a count, two entries of twelve bytes, the table.
        let table = lab.split_off(144);
        let length = u32::try_from(table.len())
            .expect("a short table")
            .to_be_bytes();
        lab.truncate(128);
        lab.extend_from_slice(&2u32.to_be_bytes());
        for signature in [b"A2B1", b"B2A1"] {
            lab.extend_from_slice(signature);
            lab.extend_from_slice(&156u32.to_be_bytes());
            lab.extend_from_slice(&length);
        }
        lab.extend_from_slice(&table);
        let mut rgb = lab.clone();
        rgb[16..20].copy_from_slice(b"RGB ");

        let route = |bytes: &[u8]| {
            let profile = Profile::parse(bytes).expect("the profile parses");
            assert!(profile.is_bidirectional(), "both tables are read");
            crate::colour::RgbRoute::of(&crate::colour::ColourSpace::Icc {
                profile: std::sync::Arc::new(profile),
            })
        };
        assert!(route(&rgb).is_some(), "three device components blend");
        assert!(route(&lab).is_none(), "L*, a* and b* do not");
    }

    /// A `'Lab '` profile is read, and its components at the range ISO 32000-2 §8.6.5.5 states.
    ///
    /// Table 67 admits four data colour spaces and `'Lab '` is the one whose components are not
    /// the unit interval: the prose under it says the range "is a function of the colour space
    /// specified by the profile", and Table 68 prints it — "𝐿 ∗ : [0 100] ; a ∗ and 𝑏 ∗ :
    /// [-128 127]".
    ///
    /// `L* = 50` is the value that tells the two readings apart, and the expectation is derived
    /// rather than read off the raster: half way up this fixture's only axis is half of D50
    /// white in XYZ, which is linear sRGB 0.5 in each channel because D50 white is what the
    /// conversion sends to (1,1,1), and sRGB's transfer makes that `1.055 × 0.5^(1/2.4) −
    /// 0.055` = 0.73535, or 188 of 255. Read at the unit interval the same value clips to the
    /// top of the table and the pixel is white, which is what a `Profile::range` of
    /// `UNIT_RANGE` produces here.
    #[test]
    fn a_lab_profiles_components_are_read_over_the_range_the_clause_states() {
        let profile = Profile::parse(&lab_data_profile()).expect("a Lab profile parses");
        assert_eq!(profile.channels(), 3, "Table 68's three components");

        let black = profile.to_rgb(&[0.0, 0.0, 0.0]);
        let white = profile.to_rgb(&[100.0, 0.0, 0.0]);
        let middle = profile.to_rgb(&[50.0, 0.0, 0.0]);
        assert!(
            black.r < 0.01 && black.g < 0.01 && black.b < 0.01,
            "{black:?}"
        );
        assert!(
            white.r > 0.99 && white.g > 0.99 && white.b > 0.99,
            "{white:?}"
        );
        for channel in [middle.r, middle.g, middle.b] {
            assert!(
                (channel - 0.735_35).abs() < 0.002,
                "half of L*'s range is half of the white point: {middle:?}"
            );
        }
    }

    /// ISO 32000-2 §8.6.5.5 Table 65's `/Range` replaces the range the data colour space states.
    ///
    /// > An array of 2 × N numbers … that shall specify the minimum and maximum valid values of
    /// > the corresponding colour components.
    ///
    /// A file stating `[0 50 -128 127 -128 127]` says its `L*` reaches the top of the table at
    /// 50, so the value the test above draws as a mid grey is white here. An array of the wrong
    /// length is not this entry and leaves the profile's own range standing.
    #[test]
    fn a_stated_range_replaces_the_one_the_data_colour_space_states() {
        let profile = Profile::parse(&lab_data_profile()).expect("a Lab profile parses");
        let stated = profile
            .clone()
            .with_range(&[(0.0, 50.0), (-128.0, 127.0), (-128.0, 127.0)]);
        let white = stated.to_rgb(&[50.0, 0.0, 0.0]);
        assert!(
            white.r > 0.99 && white.g > 0.99 && white.b > 0.99,
            "{white:?}"
        );

        let short = profile.clone().with_range(&[(0.0, 50.0)]);
        let middle = short.to_rgb(&[50.0, 0.0, 0.0]);
        assert!((middle.r - 0.735_35).abs() < 0.002, "{middle:?}");
        assert_eq!(
            short.identity(),
            profile.identity(),
            "a range that was not applied is not a different space"
        );
        assert_ne!(
            stated.identity(),
            profile.identity(),
            "one that was applied is"
        );
    }

    /// A component outside the stated range is clipped into it, not wrapped or extrapolated.
    ///
    /// ISO 32000-2 §8.4.1: "Parameters that are numeric values, such as the current colour,
    /// line width, and miter limit, shall be clipped into valid range, if necessary", and
    /// Table 65's `/Range` is what "valid range" names for this space.
    ///
    /// Asserted on [`Profile::encoded`] rather than on a colour, because a colour cannot tell
    /// the two clamps apart: every lookup table in here clamps its own input to the unit
    /// interval as well (`Lut::apply`), so an operand past the top of the range reaches the top
    /// of the table either way. This is the clause held where the clause's own bound is known,
    /// and it is the only place that knows it.
    #[test]
    fn a_component_outside_the_range_is_clipped_into_it() {
        let profile = Profile::parse(&lab_data_profile()).expect("a Lab profile parses");
        let over = profile.encoded(&[150.0, 200.0, 0.0]);
        let under = profile.encoded(&[-40.0, -200.0, 0.0]);
        assert_eq!(
            over.first().map(|slot: &f32| slot.to_bits()),
            Some(1.0_f32.to_bits()),
            "L* past 100 is L* = 100: {over:?}"
        );
        assert_eq!(
            over.get(1).map(|slot: &f32| slot.to_bits()),
            Some(1.0_f32.to_bits()),
            "a* past 127 is a* = 127: {over:?}"
        );
        assert_eq!(
            under.first().map(|slot: &f32| slot.to_bits()),
            Some(0.0_f32.to_bits()),
            "L* below 0 is L* = 0: {under:?}"
        );
        assert_eq!(
            under.get(1).map(|slot: &f32| slot.to_bits()),
            Some(0.0_f32.to_bits()),
            "a* below -128 is a* = -128: {under:?}"
        );
    }

    /// The unit range is the identity, which is what keeps every profile that is not `'Lab '`
    /// drawing the colour it drew.
    ///
    /// Table 68 gives `Gray`, `RGB` and `CMYK` the interval `[0.0 1.0]`, which is also Table
    /// 65's default for `/Range`, so [`Profile::encoded`] subtracts zero and divides by one.
    /// Asserted on the shipped sRGB profile rather than on a fixture, since that is the one
    /// this program reads most.
    #[test]
    fn the_unit_range_leaves_every_component_where_it_was() {
        let bytes: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");
        let profile = Profile::parse(bytes).expect("the shipped profile parses");
        for value in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            let encoded = profile.encoded(&[value, value, value]);
            assert_eq!(
                encoded.first().map(|slot: &f32| slot.to_bits()),
                Some(value.to_bits()),
                "the unit range is the identity, bit for bit"
            );
        }
    }

    /// ICC.1:2022 Annex F.2: a grey curve's value multiplies the connection space's white point,
    /// so every level of such a profile is a grey and is written as one, the three channels one value at all 256 levels under each intent that takes the
    /// curve (ADR 7021). The printer profile here states a tinted paper as its `wtpt`, which only
    /// the absolute intent reads, and under that intent the paper's tint is the answer and the
    /// channels are left as the conversion makes them.
    #[test]
    fn a_grey_curve_answers_a_grey_at_every_level_but_under_the_absolute_intent() {
        let paper = [0.98_f32, 1.0, 0.75];
        let profile = Profile::parse(&profile_of(
            *b"GRAY",
            *b"XYZ ",
            2,
            &[(*b"kTRC", gamma_curve(1.8)), (*b"wtpt", xyz_tag(paper))],
        ))
        .expect("a grey-curve profile parses");
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round();
        for rendering in [
            Rendering::compensating(),
            Rendering::without_black_point(),
            Rendering::new(A2b::Perceptual, true),
        ] {
            assert!(profile.answers_grey(rendering), "{rendering:?}");
            for level in 0..=255_u8 {
                let colour = profile.to_rgb_with(&[f32::from(level) / 255.0], rendering);
                assert_eq!(
                    [byte(colour.r), byte(colour.g)],
                    [byte(colour.b); 2],
                    "level {level} under {rendering:?}"
                );
            }
        }
        let absolute = Rendering::new(A2b::Absolute, false);
        assert!(!profile.answers_grey(absolute));
        let white = profile.to_rgb_with(&[1.0], absolute);
        assert!(white.b < white.r, "the paper's tint: {white:?}");
    }

    /// A one-component profile whose route is an `A2B` table states its outputs itself, and a
    /// table may state a tint, so it is not written as a grey whatever its levels come to.
    #[test]
    fn a_one_component_table_is_not_taken_for_a_grey_curve() {
        let profile = Profile::parse(&profile_of(
            *b"GRAY",
            *b"XYZ ",
            2,
            &[(*b"A2B1", mft2_tag(1, 3, &[0, 0, 0, 0xFFFF, 0x8000, 0x4000]))],
        ))
        .expect("a one-component table parses");
        assert!(!profile.answers_grey(Rendering::compensating()));
    }
}
