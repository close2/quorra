//! Building a display-list shading from a PDF shading dictionary.
//!
//! The specification's seven types collapse to four here, because several of them describe
//! the same thing in different notations. See [`pdf_render::shading`] for why that grouping
//! loses nothing a backend needs.
//!
//! # Colours are resolved now, not later
//!
//! A shading states its colours as a function of one or two parameters, in some colour
//! space. Both are resolved here: the function is evaluated and the colour space applied,
//! so the display list carries plain RGB. That keeps colour management in one place, and
//! it is also what lets the result be shared and compared — a display list holding a
//! closure could be neither.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_render::{Color, ColourGrid, Point, Ramp, Shading, ShadingKind, Transform};
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};
use rayon::iter::{IndexedParallelIterator as _, ParallelIterator as _};
use rayon::slice::ParallelSliceMut as _;

use crate::colour::{ColourSpace, Compositing, Conversion, GreyReading, Separations};
use crate::function::{Function, Value};
use crate::refusal::{Refusals, Told};

/// The most cells a function-based shading's grid will carry, whatever the device asks for.
///
/// Type 1 shadings are an arbitrary function of two variables, so unlike the other types
/// they cannot be reduced to a ramp: the display list carries the function's ingredients
/// ([`FunctionColours`]) and a backend asks for the grid its device wants. That request is a
/// number a *magnification* controls — a full page at 16× is hundreds of millions of cells —
/// and each cell is a function evaluation plus a colour conversion, so this bounds the work
/// and the memory the way `image::PREFER_DEVICE_SCALE_ABOVE` bounds a deferred mask's raster. ISO 32000-2 §10.7.3
/// says a bound of this kind is the device's to set: "each output device may have internal
/// limits". 2^22 cells is 2048×2048 — sixteen times the old fixed grid per axis — and 64 MB
/// of transient `Color` at the limit.
const MAX_FUNCTION_CELLS: u64 = 1 << 22;

/// The most evaluation steps one request for a function-based shading's colours may cost:
/// cells × [`FunctionColours::cell_cost`], in [`Function::evaluation_cost`]'s unit.
///
/// [`MAX_FUNCTION_CELLS`] bounds the cells and not what each costs, and §7.10's functions cost
/// what their file makes them: a type 4 program of 2^16 instructions, a type 0 function of 2^16
/// corners, a tint transform behind them — so 2^22 cells of one was hours of processor time from
/// a stream a few kilobytes long (review 2495's L04). §10.7.3 is the clause's own permission for
/// the answer: "each output device may have internal limits", and this is one, applied as the
/// cell bound is — the lattice halved on both axes until its price fits, so the shading is drawn
/// coarser and never refused. 2^31 steps is what a request at the cell bound costs for a
/// function of 512 steps a cell, far past any shading a producer writes (a gradient's program is
/// tens of instructions). `tests/hostile_functions.rs`'s witness, a program priced at 2.1 × 10^7
/// steps a cell, answers a 2048 × 2048 request on an 8 × 8 lattice in about half a second of
/// processor time where it took hours (ADR 5688).
const MAX_SHADING_STEPS: u64 = 1 << 31;

/// The most numbers a [`Cache`]'s memo of parsed functions keeps, summed over every function it
/// holds ([`Function::held_values`]).
///
/// 2^22 is the most samples `Function::parse` admits in one type 0 function, so the memo costs a
/// cache at most what one function at the parser's own limit costs while it is evaluated — 16 MiB
/// of `f32`. A group that would take it past this is parsed for the build that asked and not
/// kept, which costs a parse and never a colour.
const MAX_PARSED_VALUES: usize = 1 << 22;

/// Why a shading could not be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ShadingError {
    /// The `/ShadingType` is not one this crate implements.
    #[error("shading type {kind} is not implemented")]
    UnsupportedType {
        /// The type that was found.
        kind: i64,
    },
    /// The shading is structurally invalid.
    #[error("malformed shading: {detail}")]
    Malformed {
        /// What was wrong.
        detail: String,
    },
    /// Table 77's `/ColorSpace` was refused whole by the colour layer, which said why.
    ///
    /// Apart from [`Self::Malformed`] so that the interpreter reports the space as a colour space
    /// with its reason, as it reports a `cs` operand's, rather than as a shading (review 2495's
    /// L08, ADRs 5958 and 6009).
    #[error("the shading's /ColorSpace was refused by the colour layer")]
    ColourSpace {
        /// What the colour layer refused on the way, in the order it refused them.
        refused: Vec<Told>,
    },
}

/// How a shading's colours are made, beyond the shading's own dictionary.
///
/// The two travel together because every colour a shading produces needs both and neither is a
/// property of the shading: ISO 32000-2 §10.7.3's smoothness tolerance decides how finely a colour
/// function is sampled, and §8.6.5.9's and §11.4.7's [`Conversion`] decides what a set of
/// components becomes.
///
/// **§10.5's transfer function is not among them.** §11.7.5.3's NOTE says its values "are used
/// only when all colour compositing has been completed and rasterization is being performed", and
/// §11.7.5.2 chooses it by the topmost object at a point rather than by the object whose colour is
/// being made — so no colour this module makes carries one, and the display list's transfer
/// channel maps the finished device pixel instead (ADRs 1266, 1279).
///
/// The fields are `pub(crate)` rather than private because [`crate::mesh`] makes a mesh's colours
/// and is a sibling module.
#[derive(Debug, Clone, Copy)]
pub struct Colouring<'a> {
    /// How many samples §10.7.3's tolerance asks a colour function for.
    pub(crate) resolution: usize,
    /// What a set of colour components becomes on the way to what is being painted into.
    pub(crate) into: &'a Conversion,
}

impl<'a> Colouring<'a> {
    /// The colouring a graphics state asks for.
    ///
    /// `smoothness` is Table 57's `/SM`, which [`Ramp::resolution_for`] turns into a sample count —
    /// here rather than at each call site, so that the two paths a shading can take through this
    /// module cannot read the tolerance differently.
    #[must_use]
    pub fn new(smoothness: Option<f32>, into: &'a Conversion) -> Self {
        Self {
            resolution: Ramp::resolution_for(smoothness),
            into,
        }
    }
}

/// What a [`Cache`]'s parsed colour spaces are keyed by: the space's object, the identities of
/// the output intent's profile and of §11.7.2's redefining group's, §10.8.3's preference, and
/// the index of the resources' `/ColorSpace` entry — [`Cache::spaces`] says why each.
type SpaceKey = (
    ObjectId,
    Option<u128>,
    Option<u128>,
    Separations,
    GreyReading,
    usize,
);

/// Shadings already built, keyed by the object that states them.
///
/// # Why this exists, with the measurement that asked for it
///
/// A shading's colours cost the whole of its construction: every `/Function` is parsed —
/// which for a type 0 function means inflating a stream and decoding its samples — and a
/// [`Ramp`] is then 256 evaluations of it. None of that depends on *where* the shading is
/// painted, and the same object is commonly painted many times: `bug1721218_reduced.pdf`
/// runs `sh` 3576 times over three function objects, and rebuilding for each one was
/// `Function::parse` 6.7%, `Function::eval` 4.1% and `shading::ramp` 3.2% of a 54 G
/// instruction page. Caching the kind removed all of it (ADR 0069).
///
/// # Why the key is not just an identity
///
/// What a shading's `/ColorSpace` means depends on the resource dictionary in force, whatever
/// the entry's spelling. A *name* other than a family's is looked up in that dictionary's
/// `/ColorSpace` subdictionary (§8.6.5.1), and §8.6.5.6 remaps a device space through the same
/// subdictionary however the space reached the painting:
///
/// > A colour space is selected for painting each graphics object. This is either the current
/// > colour space parameter in the graphics state or a colour space given as an entry in an
/// > image XObject, inline image, or shading dictionary. Regardless of how the colour space is
/// > specified, it shall be subject to remapping as described below.
///
/// That is the bare name, the array form ADR 1001 gives it and a reference to either — and the
/// same clause carries the remapping into the base of an `Indexed` space and the alternate of a
/// `Separation` or `DeviceN` one. So one object under two resource dictionaries can be two sets
/// of colours however its space is written.
///
/// That subdictionary is the whole of what a build reads of the resources, and the build is
/// *handed* a dictionary holding it alone, so the claim is structural rather than a reading of
/// `colour.rs` — the shape `pdf_model`'s `image::RasterCache` gives its decodes. It joins the key
/// as an index into `Self::colour_spaces`, which holds each distinct entry once: an entry is
/// compared by value, and two equal entries name the same objects of one immutable document, so
/// equality is the claim that the lookups agree (ADR 1765).
#[derive(Debug, Default)]
pub struct Cache {
    /// Everything about a shading that depends on the object and the resources' `/ColorSpace`
    /// entry, keyed by that object, §10.7.3's sample count, the [`Conversion`] its colours were
    /// made under and the entry's index in [`Self::colour_spaces`].
    built: BTreeMap<(ObjectId, usize, Conversion, usize), Built>,
    /// Every resource dictionary's `/ColorSpace` entry a build has been handed, unresolved, each
    /// distinct one once, and [`Object::Null`] for a dictionary stating none.
    ///
    /// Held once rather than in every key because an entry can be large and a page can build many
    /// shadings under one: a cloned entry per key would be a cost no budget charges, the shape
    /// ADR 0798 measured in the image cache. Growing only for a *distinct* entry, it holds at most
    /// one per resource dictionary the page paints a shading from.
    colour_spaces: Vec<Object>,
    /// A `/ColorSpace` stated as an **indirect object**, parsed once.
    ///
    /// [`Self::built`] cannot help a page of *distinct* shadings, and one exists:
    /// `3129278.pdf` from the `SafeDocs` corpus states **1053 axial shadings**, each its own
    /// object and each naming the same `ICCBased` space, so nothing above was ever hit and
    /// `ColourSpace::parse` inflated and parsed that profile 1053 times — **60% of the page's
    /// 380 G interpretation instructions in `zlib`, and 17% more in `icc::Profile::parse`**.
    ///
    /// Keyed by [`ObjectId`] for [`Self::built`]'s reason turned round: a reference is what
    /// says two shadings mean *one* space, and a space stated inline is the object's own and
    /// costs nothing to parse twice. §8.6.5.1's resolution through the resource dictionary
    /// does not reach here at all — that applies to a space stated as a **name**, which has no
    /// object identity and is not put in this table.
    ///
    /// Keyed by the output intent's identity as well, because the space a
    /// `/DeviceCMYK` reference parses to depends on §14.11.5's intent (ADR 1008). One
    /// interpretation has one intent, so the second part of the key never varies within a
    /// cache's life; it is there so that the table is exact by construction rather than by
    /// that argument. The third part does vary: §11.7.2 redefines `/DeviceCMYK` inside a group
    /// whose blending space is an `ICCBased` CMYK one, so one shading painted inside and outside
    /// such a group is two spaces (ADR 2012). And by the resources' `/ColorSpace` entry, for
    /// the reason the type's own documentation gives: a reference to `/DeviceRGB` is remapped by
    /// the dictionary in force.
    spaces: BTreeMap<SpaceKey, (ColourSpace, Vec<Told>)>,
    /// Every `/Function` group stated by reference, parsed once for the cache's life; see
    /// [`Parsed`].
    functions: Parsed,
    /// What the meshes this cache has built hold, in bytes — [`Self::mesh_bytes_held`].
    mesh_bytes: usize,
}

/// The `/Function` groups a [`Cache`] has parsed, keyed by the objects that state them.
///
/// # Why this exists, with the measurement that asked for it
///
/// [`Cache::built`] is keyed by the [`Conversion`] a shading's colours were made under, and has
/// to be: one ramp under two conversions is two sets of colours. The function is not — §7.10's
/// function is its object and nothing else — and a page builds one shading under several
/// conversions: a group composited in four components is drawn once per plane (§11.4.7), and a
/// soft mask's group under its own. Each such build parsed the function again, a type 0
/// function's stream inflated and its samples decoded each time: on `bug1721218_reduced.pdf`,
/// 137 parses of 41 function objects, 145.3 M of a turn's 1 357.6 M instructions. Remembered,
/// they are 41 parses and 47.0 M, and the turn 1 258.9 M (ADR 1644). What it costs is a map
/// lookup a build and the functions held to the interpretation's end, under the bound below.
///
/// # Why it is exact
///
/// `Function::parse_group` reads the document and the object it is handed and nothing else: no
/// conversion, no resource dictionary, no graphics state. A reference resolves to one object in
/// one immutable document, and one cache serves one document — the interpreter takes it out for
/// the span of an imported page (§8.10.4) — so the group a key names is the group a second parse
/// would make. A `/Function` stated inline has no identity to key by and is parsed as it was.
///
/// # What it holds
///
/// At most [`MAX_PARSED_VALUES`] numbers, counted as each group is kept; past that a group is
/// parsed and not kept. A failed parse is not kept, for [`Cache::build`]'s reason.
#[derive(Debug)]
struct Parsed {
    /// Each group, by how the shading's `/Function` entry names it.
    groups: BTreeMap<Stated, Arc<[Function]>>,
    /// The numbers [`Self::groups`] holds between them.
    held: usize,
    /// The most numbers it may hold: [`MAX_PARSED_VALUES`] everywhere but a test.
    limit: usize,
}

impl Default for Parsed {
    fn default() -> Self {
        Self {
            groups: BTreeMap::new(),
            held: 0,
            limit: MAX_PARSED_VALUES,
        }
    }
}

/// How a shading's `/Function` entry names the objects its group is parsed from.
///
/// Two variants rather than one list, because the two spellings are two different questions to
/// `Function::parse_group`: `/Function 12 0 R` takes the group from whatever object 12 is — one
/// function, or an array of them — while `/Function [12 0 R]` takes object 12 as a function, and
/// refuses it if it is an array. Keyed as one list, the second would be answered with the first's
/// group.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Stated {
    /// `/Function 12 0 R`.
    Reference(ObjectId),
    /// `/Function [12 0 R 13 0 R 14 0 R]`, every member a reference.
    Members(Vec<ObjectId>),
}

impl Stated {
    /// The key a `/Function` entry states, or `None` where any of it is stated inline.
    fn of(entry: Option<&Object>) -> Option<Self> {
        match entry? {
            Object::Reference(id) => Some(Self::Reference(*id)),
            Object::Array(items) => items
                .iter()
                .map(Object::as_reference)
                .collect::<Option<Vec<_>>>()
                .map(Self::Members),
            _ => None,
        }
    }
}

impl Parsed {
    /// The shading dictionary `dict`'s `/Function` group, parsed or remembered.
    ///
    /// # Errors
    ///
    /// [`ShadingError::Malformed`] with the parser's own reason, as every caller reported it.
    fn group(
        &mut self,
        document: &Document,
        dict: &Dictionary,
    ) -> Result<Arc<[Function]>, ShadingError> {
        let key = Stated::of(dict.get("Function"));
        if let Some(group) = key.as_ref().and_then(|key| self.groups.get(key)) {
            return Ok(Arc::clone(group));
        }
        let group: Arc<[Function]> =
            Function::parse_group(document, &document.get_key(dict, "Function"))
                .map_err(|e| ShadingError::Malformed {
                    detail: e.to_string(),
                })?
                .into();
        if let Some(key) = key {
            let values = group
                .iter()
                .map(Function::held_values)
                .fold(0, usize::saturating_add);
            if let Some(held) = self
                .held
                .checked_add(values)
                .filter(|held| *held <= self.limit)
            {
                self.held = held;
                self.groups.insert(key, Arc::clone(&group));
            }
        }
        Ok(group)
    }
}

/// What a mesh shading holds in bytes, and zero for every other kind — [`Cache::mesh_bytes_held`].
fn mesh_bytes(kind: &ShadingKind) -> usize {
    let ShadingKind::Mesh {
        triangles, patches, ..
    } = kind
    else {
        return 0;
    };
    let triangles = triangles
        .len()
        .saturating_mul(size_of::<pdf_render::Triangle>());
    let patches = patches.as_ref().map_or(0, |mesh| {
        mesh.patches.iter().fold(0_usize, |total, patch| {
            let lattice = match &patch.corners {
                pdf_render::PatchCorners::Grid(lattice) => {
                    lattice.colours().len().saturating_mul(size_of::<Color>())
                }
                _ => 0,
            };
            total
                .saturating_add(size_of::<pdf_render::SurfacePatch>())
                .saturating_add(lattice)
        })
    });
    triangles.saturating_add(patches)
}

/// The half of a shading [`Cache`] can remember: everything but the caller's transform.
///
/// A struct rather than the tuple this used to be, because the third member arrived and three
/// anonymous fields in a map value is a type nobody can read at the call site.
#[derive(Debug, Clone)]
struct Built {
    /// The geometry and the colours.
    kind: Arc<ShadingKind>,
    /// The shading's own matrix: `/Matrix` for a type 1 and the identity for every other type.
    own: Transform,
    /// Table 77's `/Background`, resolved through the shading's own colour space.
    ///
    /// Remembered beside the colours because it is made the same way — a colour in the
    /// shading's own space, so §10.7.3's resolution and the [`Conversion`] this table is keyed
    /// by decide it exactly as they decide the ramp's.
    background: Option<Color>,
    /// Table 77's `/AntiAlias`, where the shading has a function to filter
    /// ([`Shading::anti_alias`]).
    anti_alias: bool,
    /// [`crate::mesh::MAX_TRIANGLES`] stopped this mesh's stream part-way.
    ///
    /// Remembered with the colours because it is a property of the object and of this
    /// program's constants together, exactly as the colours are: the same stream read again
    /// under the same build is cut in the same place. It leaves the cache as
    /// [`Shaded::truncated`] so that the interpreter can report it — a bound that stops a
    /// document's mesh part-way and says nothing is the silent drop `pdf_model::content`'s module
    /// documentation forbids, and every other bound in that module is already reported as
    /// `pdf_model::Unsupported::LimitReached`.
    truncated: Option<&'static str>,
    /// The fault of the mesh stream's own that stopped its reading part-way; see
    /// [`Shaded::malformed`]. A property of the object alone, so remembered with it.
    malformed: Option<crate::mesh::MeshFault>,
    /// §8.7.4.4's subdivision of this mesh stopped short of §10.7.3's tolerance; see
    /// [`Shaded::coarse`].
    coarse: bool,
    /// What the colour layer refused reading the shading's colour space; see [`Shaded::refused`].
    refused: Vec<Told>,
}

/// A built shading, and what a bound this program set cost it.
///
/// The pair exists because [`Cache::build`]'s two callers are inside the interpreter, which is
/// the only place that can raise a report — and returning a bare [`Shading`] would let the one
/// bound in this family stop a mesh in silence.
#[derive(Debug, Clone)]
pub struct Shaded {
    /// The shading to paint.
    pub shading: Shading,
    /// The bound that stopped this shading's mesh stream part-way, by name, so the geometry is
    /// some of what the document states rather than all of it.
    ///
    /// `None` where the whole stream was read. Which bound depends on the type: a triangle mesh
    /// is stopped by a count of triangles and a patch mesh by a count of patches, and the two
    /// are separate numbers counting separate things, so the report says which (ADR 1217).
    pub truncated: Option<&'static str>,
    /// The fault of the mesh stream's own that stopped its reading part-way, so the geometry is
    /// the whole triangles or patches before it and none after (ISO 32000-2 §8.7.4.5.5's "an
    /// error occurs"; [`crate::mesh::MeshFault`]).
    ///
    /// `None` where the stream was read to its end or to a bound, and for every shading that is
    /// not a mesh. A fault at the stream's first triangle leaves no mesh at all, which is
    /// [`ShadingError::Malformed`] rather than this.
    pub malformed: Option<crate::mesh::MeshFault>,
    /// A bound in [`crate::mesh`] stopped ISO 32000-2 §8.7.4.4's subdivision of this shading's
    /// mesh with a triangle still outside §10.7.3's tolerance, so somewhere in it the
    /// rasteriser's interpolation between device colours stands in for the clause's
    /// interpolation in the shading's own space by more than the tolerance allows. The triangles
    /// are all of what the document states; what is coarser than asked is the colour between
    /// them.
    pub coarse: bool,
    /// What the colour layer refused on the way to Table 77's `/ColorSpace` — a profile a bound
    /// stopped, a tint transform it would not build — each with what stood in, for the
    /// interpreter to report as it reports a `cs` operand's (review 2495's L08, ADRs 5958 and
    /// 6009). Empty where the space was read whole.
    pub refused: Vec<Told>,
}

impl Cache {
    /// Builds a shading, reusing an earlier build of the same object where it is sound to.
    ///
    /// `transform` maps the shading's own coordinates into the space the caller will draw
    /// in, and is the one part of the answer that is not cached — it is why the same
    /// shading painted twice is two commands.
    ///
    /// # Errors
    ///
    /// See [`ShadingError`]. A failed build is not remembered: it is rare, it is reported
    /// once by the caller's own deduplication, and remembering an error would mean deciding
    /// whether the error is a property of the object or of the moment.
    pub fn build(
        &mut self,
        document: &Document,
        object: &Object,
        resources: &Dictionary,
        transform: Transform,
        colouring: Colouring<'_>,
    ) -> Result<Shaded, ShadingError> {
        // §10.7.3's tolerance is part of the key rather than of the object: the same shading
        // painted under two `/SM` values is two sets of colours, and a page that changes it
        // between paintings has said so.
        let resolution = colouring.resolution;
        let colour_spaces = self.colour_spaces_of(resources);
        let key = object.as_reference();
        if let Some(id) = key
            && let Some(built) =
                self.built
                    .get(&(id, resolution, colouring.into.clone(), colour_spaces))
        {
            return Ok(Shaded {
                shading: Shading {
                    kind: Arc::clone(&built.kind),
                    transform: built.own.then(transform),
                    background: built.background,
                    anti_alias: built.anti_alias,
                },
                truncated: built.truncated,
                malformed: built.malformed,
                coarse: built.coarse,
                refused: built.refused.clone(),
            });
        }
        let handed = self.handed(colour_spaces);
        let refusals = Refusals::new();
        let space = self.space_of(
            document,
            object,
            (&handed, colour_spaces),
            colouring.into,
            &refusals,
        );
        let built = kind_of(
            document,
            object,
            &handed,
            space,
            colouring,
            (&mut self.functions, &refusals),
        )?;
        self.mesh_bytes = self.mesh_bytes.saturating_add(mesh_bytes(&built.kind));
        if let Some(id) = key {
            self.built.insert(
                (id, resolution, colouring.into.clone(), colour_spaces),
                built.clone(),
            );
        }
        Ok(Shaded {
            shading: Shading {
                kind: built.kind,
                transform: built.own.then(transform),
                background: built.background,
                anti_alias: built.anti_alias,
            },
            truncated: built.truncated,
            malformed: built.malformed,
            coarse: built.coarse,
            refused: built.refused,
        })
    }

    /// The bytes the meshes this cache has built hold: their triangles, their patches and the
    /// lattices ADR 2546 converts a bending patch's colours at.
    ///
    /// A mesh is bounded on its own — [`crate::mesh::MAX_TRIANGLES`], [`crate::mesh::MAX_PATCHES`]
    /// and the lattice's conversions — and a page can paint many of them, each its own object.
    /// So what they hold together is one more thing a page can exhaust, and the interpreter
    /// charges this figure to the page's memory bound beside its list, as it charges the presses
    /// (ADR 2532). Every build adds to it and nothing is taken back, because a built mesh is kept
    /// by this cache, or by the display list that paints it, until the interpretation ends.
    #[must_use]
    pub const fn mesh_bytes_held(&self) -> usize {
        self.mesh_bytes
    }

    /// Takes the builds of `other`, a cache filled reading another part of the same page, into
    /// this one, each key still once, so that [`Self::mesh_bytes_held`] is what one cache would
    /// hold that had built everything the two did.
    ///
    /// A page read in pieces gives each piece a cache of its own on a thread of its own (`pdf_model`'s
    /// divided reading, ADR 1880), and the page holds what they built together: one object painted
    /// by two pieces is one build to the page read whole, and is one here (ADR 6293). A build of a
    /// shading stated inline has no key and is counted as built, as [`Self::build`] counts every
    /// such build. The key's resources entry is found again in this cache's own table, since each
    /// cache numbers the entries in the order it met them. The parsed spaces and functions are
    /// memos and stay behind.
    pub fn absorb(&mut self, other: Self) {
        let mut keyed = 0_usize;
        for ((id, resolution, into, entry), built) in other.built {
            let bytes = mesh_bytes(&built.kind);
            keyed = keyed.saturating_add(bytes);
            // not a repair: `other` gave this index out for an entry of its own table.
            let Some(stated) = other.colour_spaces.get(entry) else {
                continue;
            };
            let index = self.index_of(stated);
            if let std::collections::btree_map::Entry::Vacant(slot) =
                self.built.entry((id, resolution, into, index))
            {
                self.mesh_bytes = self.mesh_bytes.saturating_add(bytes);
                slot.insert(built);
            }
        }
        self.mesh_bytes = self
            .mesh_bytes
            .saturating_add(other.mesh_bytes.saturating_sub(keyed));
    }

    /// This shading's colour space, parsed once where the shading states it by reference.
    ///
    /// `None` where there is nothing to remember — an inline space, or a name — and
    /// [`kind_of`] then parses it itself, which is what it did for every shading before this
    /// table existed. `resources` is the dictionary [`Self::colour_spaces_of`] handed the build,
    /// with its entry's index. What the parse refused is remembered with the space and handed to
    /// `refusals` at every build that reads it, so a second shading naming the same space
    /// reports what the first did.
    fn space_of(
        &mut self,
        document: &Document,
        object: &Object,
        (resources, colour_spaces): (&Dictionary, usize),
        into: &Conversion,
        refusals: &Refusals,
    ) -> Option<ColourSpace> {
        let dict = dictionary_of(document, object)?;
        let id = dict.get("ColorSpace")?.as_reference()?;
        // §10.8.3's preference is in the key because it decides what a `DeviceN` space means:
        // two interpretations of one page under the two answers are two spaces (ADR 1229), and
        // the grey reading for the same reason about `DeviceGray` (ADR 2712).
        let key = (
            id,
            into.output_intent()
                .as_ref()
                .and_then(ColourSpace::profile_identity),
            into.cmyk_group()
                .as_ref()
                .and_then(ColourSpace::profile_identity),
            into.separations(),
            into.grey(),
            colour_spaces,
        );
        if let Some((space, refused)) = self.spaces.get(&key) {
            for refusal in refused {
                refusals.push(*refusal);
            }
            return Some(space.clone());
        }
        let own = Refusals::new();
        let space = into.parse_space_reporting(document, &Object::Reference(id), resources, &own);
        let refused = own.take();
        for refusal in &refused {
            refusals.push(*refusal);
        }
        let space = space?;
        self.spaces.insert(key, (space.clone(), refused));
        Some(space)
    }

    /// The index of `resources`' `/ColorSpace` entry in [`Self::colour_spaces`], which a hit
    /// pays one comparison per distinct entry for and nothing else: the entry is cloned only the
    /// first time it is seen.
    fn colour_spaces_of(&mut self, resources: &Dictionary) -> usize {
        let entry = resources.get(COLOUR_SPACES).unwrap_or(&NO_COLOUR_SPACES);
        self.index_of(entry)
    }

    /// The index of `entry` in [`Self::colour_spaces`], which it is given where it is not yet
    /// there.
    fn index_of(&mut self, entry: &Object) -> usize {
        if let Some(index) = self.colour_spaces.iter().position(|seen| seen == entry) {
            return index;
        }
        self.colour_spaces.push(entry.clone());
        self.colour_spaces.len().saturating_sub(1)
    }

    /// The dictionary a build is handed in place of the resources: the `/ColorSpace` entry at
    /// `index` and nothing else, so that a lookup of anything else finds nothing on a miss and
    /// nothing on a hit alike.
    fn handed(&self, index: usize) -> Dictionary {
        let mut handed = Dictionary::new();
        if let Some(entry) = self
            .colour_spaces
            .get(index)
            .filter(|entry| !matches!(entry, Object::Null))
        {
            handed.insert(Name::new(COLOUR_SPACES.as_bytes()), entry.clone());
        }
        handed
    }
}

/// The key of §7.8.3 Table 34's entry a shading's colour space is resolved through.
const COLOUR_SPACES: &str = "ColorSpace";

/// What a resource dictionary without a `/ColorSpace` entry is compared as.
static NO_COLOUR_SPACES: Object = Object::Null;

/// The shading dictionary of an object, whether it is a dictionary or a stream.
pub(crate) fn dictionary_of(document: &Document, object: &Object) -> Option<Dictionary> {
    match document.resolve(object) {
        Object::Dictionary(dict) => Some(dict),
        Object::Stream(stream) => Some(stream.dict.clone()),
        _ => None,
    }
}

/// Builds a shading from its dictionary.
///
/// `transform` maps the shading's own coordinates into the space the caller will draw in.
///
/// Callers that paint many shadings should hold a [`Cache`] and use [`Cache::build`]; this
/// is the uncached spelling, kept for callers with one shading to build.
///
/// # Errors
///
/// See [`ShadingError`].
pub fn build(
    document: &Document,
    object: &Object,
    resources: &Dictionary,
    transform: Transform,
) -> Result<Shaded, ShadingError> {
    let refusals = Refusals::new();
    let built = kind_of(
        document,
        object,
        resources,
        None,
        Colouring::new(None, &Conversion::device()),
        (&mut Parsed::default(), &refusals),
    )?;
    Ok(Shaded {
        shading: Shading {
            kind: built.kind,
            transform: built.own.then(transform),
            background: built.background,
            anti_alias: built.anti_alias,
        },
        truncated: built.truncated,
        malformed: built.malformed,
        coarse: built.coarse,
        refused: built.refused,
    })
}

/// The half of a shading that depends on the object alone: its colours and its own matrix.
///
/// Every colour below is the shading's own, converted and nothing more: §10.5's function is applied
/// to the finished device pixel rather than here (see [`Colouring`]), so a ramp is a sampling of
/// the shading's colour function and §10.7.3's simplifier measures the colours the function makes.
///
/// # Errors
///
/// See [`ShadingError`].
fn kind_of(
    document: &Document,
    object: &Object,
    resources: &Dictionary,
    space: Option<ColourSpace>,
    colouring: Colouring<'_>,
    (functions, refusals): (&mut Parsed, &Refusals),
) -> Result<Built, ShadingError> {
    let resolved = document.resolve(object);
    let dict = match &resolved {
        Object::Dictionary(dict) => dict.clone(),
        Object::Stream(stream) => stream.dict.clone(),
        _ => {
            return Err(ShadingError::Malformed {
                detail: "not a dictionary or stream".to_owned(),
            });
        }
    };

    let kind =
        document
            .integer_key(&dict, "ShadingType")
            .ok_or_else(|| ShadingError::Malformed {
                detail: "no /ShadingType".to_owned(),
            })?;

    // Table 77's `/ColorSpace`, under §8.6.5.6's defaults and §14.11.5's output intent, so that
    // a `/DeviceCMYK` shading on a page with an intent is the intent's colours, as a fill beside
    // it is (ADR 1008). The intent travels in `colouring.into` with the target and the
    // black point, which is how every route that converts after the interpreter gets it.
    let space = if let Some(space) = space {
        space
    } else {
        let parsed = colouring.into.parse_space_reporting(
            document,
            &document.get_key(&dict, "ColorSpace"),
            resources,
            refusals,
        );
        if let Some(space) = parsed {
            space
        } else {
            let refused = refusals.take();
            return Err(if refused.iter().any(Told::is_refusal) {
                ShadingError::ColourSpace { refused }
            } else {
                ShadingError::Malformed {
                    detail: "unsupported /ColorSpace".to_owned(),
                }
            });
        }
    };
    // ISO 32000-2 Table 77 makes the entry "any colour space except a Pattern space", and
    // §8.7.1 says why none can be: a `Pattern` space uses "pattern objects as the equivalent of
    // colour values instead of the numeric component values used with other spaces", so no
    // number a shading's function returns names a colour in one. The shading is refused, and the
    // caller says so, rather than its numbers being drawn in whatever colour a `Pattern` space's
    // conversion falls back on.
    if matches!(space, ColourSpace::Pattern { .. }) {
        return Err(ShadingError::Malformed {
            detail: "/ColorSpace is a Pattern space, which Table 77 excludes".to_owned(),
        });
    }

    let mut truncated = None;
    let mut malformed = None;
    let mut coarse = false;
    let (kind, own) = match kind {
        // Only a type 1 shading has a `/Matrix`, which places its domain rectangle within
        // the shading's own space. It composes ahead of the caller's transform rather than
        // being carried separately, so the display list needs only one transform per
        // shading.
        1 => (
            function_based(
                document,
                &dict,
                &space,
                colouring,
                functions,
                anti_alias(document, &dict),
            )?,
            function_based_matrix(document, object, &dict),
        ),
        2 => (
            axial(document, &dict, &space, colouring, functions)?,
            Transform::IDENTITY,
        ),
        3 => (
            radial(document, &dict, &space, colouring, functions)?,
            Transform::IDENTITY,
        ),
        4..=7 => {
            let (kind, read) = mesh(
                document, &resolved, &dict, &space, kind, colouring, functions,
            )?;
            truncated = read.truncated;
            malformed = read.malformed;
            coarse = read.coarse;
            (kind, Transform::IDENTITY)
        }
        other => return Err(ShadingError::UnsupportedType { kind: other }),
    };

    // Table 77's flag asks to "filter the shading function", so it means something wherever
    // the colours are a function's: every type 1, 2 and 3, and a mesh only where its corners
    // carry §8.7.4.5.5's parametric value. A mesh whose corners carry colours has no function,
    // and its Gouraud interpolation is linear between them — there is nothing to filter.
    let filters = match &kind {
        ShadingKind::Mesh { ramp, .. } => ramp.is_some(),
        _ => true,
    };
    Ok(Built {
        kind: Arc::new(kind),
        own,
        background: background_of(document, &dict, &space, colouring),
        anti_alias: filters && anti_alias(document, &dict),
        truncated,
        malformed,
        coarse,
        refused: refusals.take(),
    })
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/BBox`, if the shading dictionary states one.
///
/// > An array of four numbers giving the left, bottom, right, and top coordinates,
/// > respectively, of the shading's bou nding box. The coordinates shall be interpreted in
/// > the shading's target coordinate space. If present, this bounding box shall be applied
/// > as a temporary clipping boundary when the shading is painted, in addition to the
/// > current clipping path and any other clipping boundaries in effect at that time.
///
/// Returned as four numbers rather than applied here, for two reasons the clause states. It
/// is in the shading's *target* space — the space the caller paints into — where everything
/// else in this module is in the shading's own; and it is a **clip**, which is the
/// interpreter's to compose, not a property of the gradient. NOTE 2 is a reminder that it
/// is a clip like any other: a `BBox` of zero height or width "will still paint one pixel".
#[must_use]
pub fn bbox_of(document: &Document, object: &Object) -> Option<[f32; 4]> {
    let resolved = document.resolve(object);
    let dict = match &resolved {
        Object::Dictionary(dict) => dict.clone(),
        Object::Stream(stream) => stream.dict.clone(),
        _ => return None,
    };
    let array = document.get_key(&dict, "BBox");
    let values: Vec<f32> = array
        .as_array()?
        .iter()
        // Each value's meaning is its place, so nothing is read past one that is no number.
        .map_while(|item| document.resolve(item).as_number().map(narrow))
        .collect();
    <[f32; 4]>::try_from(values.as_slice()).ok()
}

/// How many components ISO 32000-2 §8.7.4.3 Table 77's `/Background` states, if it states any.
///
/// > An array of colour components appropriate to the colour space, specifying a single
/// > background colour value. If present, this colour shall be used, before any painting
/// > operation involving the shading, to fill those portions of the area to be painted that
/// > lie outside the bounds of the shading object.
///
/// **The count rather than the colour**, because the count is what says whether the entry is
/// usable at all: Table 77 requires "an array of colour components appropriate to the colour
/// space", and `background_of` answers `None` both for a shading that states no background
/// and for one whose array the space cannot read. The interpreter tells those two apart with
/// this, and reports the second (trap 5) rather than guessing at a colour the file did not give.
#[must_use]
pub fn background_components(document: &Document, object: &Object) -> Option<usize> {
    let dict = dictionary_of(document, object)?;
    let array = document.get_key(&dict, "Background");
    array.as_array().map(<[Object]>::len)
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/Background`, resolved through the shading's colour space.
///
/// > An array of colour components appropriate to the colour space, specifying a single
/// > background colour value.
///
/// *Appropriate to the colour space* is a count, so an array of any other length states no
/// colour and this answers `None` — the same answer as an absent entry, which is why
/// [`background_components`] exists beside it for the caller that has to report the difference.
///
/// It goes through the same [`Conversion`] as every colour the shading's ramp carries: the wash is
/// painted by the same operation, into the same group, as the shading it surrounds.
fn background_of(
    document: &Document,
    dict: &Dictionary,
    space: &ColourSpace,
    colouring: Colouring<'_>,
) -> Option<Color> {
    let array = document.get_key(dict, "Background");
    let components: Vec<f32> = array
        .as_array()?
        .iter()
        // Each value's meaning is its place, so nothing is read past one that is no number.
        .map_while(|item| document.resolve(item).as_number().map(narrow))
        .collect();
    if components.len() != space.components() {
        return None;
    }
    Some(colouring.into.paint(space, &components))
}

/// Reads `/Coords` as its first `N` values, or `None` where one of them is not a number an `f32`
/// holds.
///
/// Each value's meaning is its place, so one that is no number leaves no array of `N`: read
/// without it, every later value would stand for the one before.
fn coords<const N: usize>(document: &Document, dict: &Dictionary) -> Option<[f32; N]> {
    let array = document.get_key(dict, "Coords");
    let items = array.as_array()?.get(..N)?;
    let mut values = [0.0_f32; N];
    for (value, item) in values.iter_mut().zip(items) {
        *value = document
            .resolve(item)
            .as_number()
            .map(narrow)
            .filter(|value| value.is_finite())?;
    }
    Some(values)
}

/// Reads `/Extend`, which defaults to no extension at either end.
fn extend(document: &Document, dict: &Dictionary) -> (bool, bool) {
    let array = document.get_key(dict, "Extend");
    let Some(items) = array.as_array() else {
        return (false, false);
    };
    let at = |index: usize| {
        items
            .get(index)
            .map(|item| document.resolve(item))
            .is_some_and(|item| matches!(item, Object::Boolean(true)))
    };
    (at(0), at(1))
}

/// Reads ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias`, whose "Default value: false".
fn anti_alias(document: &Document, dict: &Dictionary) -> bool {
    matches!(document.get_key(dict, "AntiAlias"), Object::Boolean(true))
}

/// Whether the shading `object` asks for §8.7.4.3 Table 77's filter over a function it has — the
/// condition a built shading's [`Shading::anti_alias`] holds, read from the dictionary without
/// building the shading.
///
/// > ( Optional ) A flag indicating whether to filter the shading function to prevent aliasing
/// > artifacts.
///
/// Types 1, 2 and 3 always have a function; a mesh (types 4 to 7) has one only where it states
/// `/Function` (Tables 82 to 84).
#[must_use]
pub fn filters(document: &Document, object: &Object) -> bool {
    let Some(dict) = dictionary_of(document, object) else {
        return false;
    };
    anti_alias(document, &dict)
        && match document.integer_key(&dict, "ShadingType") {
            Some(1..=3) => true,
            Some(4..=7) => !matches!(document.get_key(&dict, "Function"), Object::Null),
            _ => false,
        }
}

/// Reads `/Domain`, which defaults to the unit interval.
fn domain(document: &Document, dict: &Dictionary) -> (f32, f32) {
    let array = document.get_key(dict, "Domain");
    let Some(items) = array.as_array() else {
        return (0.0, 1.0);
    };
    let at = |index: usize, fallback: f32| {
        items
            .get(index)
            .map(|item| document.resolve(item))
            .and_then(|item| item.as_number())
            .map_or(fallback, narrow)
    };
    (at(0, 0.0), at(1, 1.0))
}

/// Samples a shading's colour function across its domain into a ramp.
fn ramp(
    document: &Document,
    dict: &Dictionary,
    space: &ColourSpace,
    colouring: Colouring<'_>,
    parsed: &mut Parsed,
) -> Result<Ramp, ShadingError> {
    let functions = parsed.group(document, dict)?;
    if functions.is_empty() {
        return Err(ShadingError::Malformed {
            detail: "no /Function".to_owned(),
        });
    }
    let (low, high) = domain(document, dict);
    let breaks = breakpoints_over(&functions, low, high);

    let ramp = Ramp::sample_across_at(colouring.resolution, &breaks, |t| {
        let parameter = low + t * (high - low);
        colour_from(&functions, &[parameter], space, colouring.into)
    });
    // §7.10.5.3's errors that depend on the input surface here, once the whole ramp is sampled;
    // a ramp drawn from the evaluator's stand-ins would be a gradient the file never described.
    if let Some(fault) = functions.iter().find_map(Function::evaluation_fault) {
        return Err(ShadingError::Malformed {
            detail: fault.to_string(),
        });
    }
    Ok(ramp)
}

/// Where a shading's functions jump, as fractions of the interval `low` to `high`.
///
/// §8.7.4.5.3 makes the colour at a point whatever the function says it is, and a type 3
/// function with two equal `/Bounds` says one colour up to a point and another after it — a
/// step, which a table of evenly spaced samples cannot hold. [`Ramp::sample_across_at`] puts a
/// pair of stops at each of these.
///
/// The interval is the shading's own parameter: `/Domain` for an axial or radial shading, and
/// for a mesh the `/Decode` pair Table 81 gives the parametric value. A zero-width interval
/// states one colour and has nowhere for a break to sit.
pub(crate) fn breakpoints_over(functions: &[Function], low: f32, high: f32) -> Vec<f32> {
    let span = high - low;
    if span.abs() <= f32::EPSILON {
        return Vec::new();
    }
    functions
        .iter()
        .flat_map(Function::breakpoints)
        .map(|at| (at - low) / span)
        .collect()
}

/// Evaluates a shading's functions at a point and converts the result to RGB.
///
/// A shading gives either one function producing every component or one function per
/// component; both are handled by concatenating the outputs.
///
/// This is the once-only form, for the handful of points a ramp or an opacity question asks
/// about. A grid asks per cell and uses [`colour_into`] with a buffer of its own.
fn colour_from(
    functions: &[Function],
    inputs: &[f32],
    space: &ColourSpace,
    into: &Conversion,
) -> Color {
    colour_into(functions, inputs, space, into, &mut Components::default())
}

/// The buffers one thread reuses across a grid of [`colour_into`] calls.
///
/// Two of them for the outputs because a shading's `/Function` may be a *group*: the group's
/// outputs are concatenated in `all`, and `one` is where a member writes before being appended.
/// A group of one — which is what almost every shading has — writes straight into `all` and
/// never touches `one`.
#[derive(Default)]
struct Components {
    /// Every component of one cell's colour, in the order the group produces them.
    all: Vec<f32>,
    /// One member function's outputs, when the group has more than one member.
    one: Vec<f32>,
    /// A §7.10.5 program's operand stack, which holds typed values rather than components and
    /// so cannot be either of the buffers above (ADR 0371). Untouched by every other function
    /// type.
    stack: Vec<Value>,
}

/// [`colour_from`] reusing the caller's buffers, which is what a device-resolution grid needs.
///
/// Same colour, same bits; the difference is that a million cells no longer mean a million
/// allocations. ADR 0364.
fn colour_into(
    functions: &[Function],
    inputs: &[f32],
    space: &ColourSpace,
    into: &Conversion,
    scratch: &mut Components,
) -> Color {
    if let [only] = functions {
        only.eval_into(inputs, &mut scratch.all, &mut scratch.stack);
    } else {
        scratch.all.clear();
        for function in functions {
            function.eval_into(inputs, &mut scratch.one, &mut scratch.stack);
            scratch.all.extend_from_slice(&scratch.one);
        }
    }
    into.paint(space, &scratch.all)
}

fn axial(
    document: &Document,
    dict: &Dictionary,
    space: &ColourSpace,
    colouring: Colouring<'_>,
    parsed: &mut Parsed,
) -> Result<ShadingKind, ShadingError> {
    let [x0, y0, x1, y1] = coords::<4>(document, dict).ok_or_else(|| ShadingError::Malformed {
        detail: "an axial shading needs four /Coords".to_owned(),
    })?;
    Ok(ShadingKind::Axial {
        start: Point::new(x0, y0),
        end: Point::new(x1, y1),
        ramp: ramp(document, dict, space, colouring, parsed)?,
        extend: extend(document, dict),
    })
}

fn radial(
    document: &Document,
    dict: &Dictionary,
    space: &ColourSpace,
    colouring: Colouring<'_>,
    parsed: &mut Parsed,
) -> Result<ShadingKind, ShadingError> {
    let [x0, y0, r0, x1, y1, r1] =
        coords::<6>(document, dict).ok_or_else(|| ShadingError::Malformed {
            detail: "a radial shading needs six /Coords".to_owned(),
        })?;
    // A negative radius is not a circle. Refusing beats drawing a mirrored gradient.
    if r0 < 0.0 || r1 < 0.0 {
        return Err(ShadingError::Malformed {
            detail: "a radial shading has a negative radius".to_owned(),
        });
    }
    Ok(ShadingKind::Radial {
        start: Point::new(x0, y0),
        start_radius: r0,
        end: Point::new(x1, y1),
        end_radius: r1,
        ramp: ramp(document, dict, space, colouring, parsed)?,
        extend: extend(document, dict),
    })
}

/// What a bound or a fault of the stream cost a mesh, beside the mesh: what [`Built`] carries on
/// to the interpreter, kept apart from the geometry so that none of it can be dropped by accident.
#[derive(Debug, Clone, Copy)]
struct MeshBounds {
    /// The bound that stopped the stream part-way, by name; [`Shaded::truncated`].
    truncated: Option<&'static str>,
    /// The fault of the stream's own that stopped it part-way; [`Shaded::malformed`].
    malformed: Option<crate::mesh::MeshFault>,
    /// §8.7.4.4's subdivision stopped short of §10.7.3's tolerance; [`Shaded::coarse`].
    coarse: bool,
}

/// Reads one of the four mesh types into triangles.
///
/// The second half of the answer is what the two bounds in [`crate::mesh`] and a fault of the
/// stream's own did to it, which travels to the interpreter as [`Shaded::truncated`],
/// [`Shaded::coarse`] and [`Shaded::malformed`].
fn mesh(
    document: &Document,
    object: &Object,
    dict: &Dictionary,
    space: &ColourSpace,
    kind: i64,
    colouring: Colouring<'_>,
    parsed: &mut Parsed,
) -> Result<(ShadingKind, MeshBounds), ShadingError> {
    let stream = object.as_stream().ok_or_else(|| ShadingError::Malformed {
        detail: "a mesh shading must be a stream".to_owned(),
    })?;

    // A mesh may state colours directly or as a single parameter through a function; the
    // reader needs to know which, so `/Function` is optional here rather than required.
    let functions = match document.get_key(dict, "Function") {
        Object::Null => Arc::from([]),
        _ => parsed.group(document, dict)?,
    };

    let read = crate::mesh::read(document, stream, kind, space, &functions, colouring).ok_or_else(
        || ShadingError::Malformed {
            detail: format!("the type {kind} mesh stream could not be read"),
        },
    )?;
    // A fault before the first whole triangle or patch leaves nothing to draw, so the shading is
    // refused, by the fault's own sentence.
    if let Some(fault) = read.malformed
        && read.triangles.is_empty()
        && read.patches.is_none()
    {
        return Err(ShadingError::Malformed {
            detail: format!(
                "the type {kind} mesh stream holds no whole triangle or patch before its fault: \
                 {fault}"
            ),
        });
    }

    Ok((
        ShadingKind::Mesh {
            triangles: read.triangles.into(),
            patches: read.patches,
            ramp: read.ramp,
        },
        MeshBounds {
            truncated: read.truncated,
            malformed: read.malformed,
            coarse: read.coarse,
        },
    ))
}

fn function_based(
    document: &Document,
    dict: &Dictionary,
    space: &ColourSpace,
    colouring: Colouring<'_>,
    parsed: &mut Parsed,
    filtered: bool,
) -> Result<ShadingKind, ShadingError> {
    let functions = parsed.group(document, dict)?;
    if functions.is_empty() {
        return Err(ShadingError::Malformed {
            detail: "no /Function".to_owned(),
        });
    }

    // A type 1 shading's `/Domain` is a rectangle rather than an interval.
    let array = document.get_key(dict, "Domain");
    let values: Vec<f32> = array.as_array().map_or_default(|items| {
        items
            .iter()
            // Each value's meaning is its place, so nothing is read past one that is no number.
            .map_while(|item| document.resolve(item).as_number().map(narrow))
            .collect()
    });
    let rectangle = <[f32; 4]>::try_from(values.as_slice()).unwrap_or([0.0, 1.0, 0.0, 1.0]);

    // A conversion's alpha is the space's rather than the value's — the one colour space
    // whose colours are not opaque, §8.6.6.4's `/None` colourant, discards its output for
    // *every* tint — so one evaluation at the domain's corner answers §11.4.6's opacity
    // question for the whole domain, without the function being evaluated anywhere else
    // before a device asks for its grid.
    let [x0, _, y0, _] = rectangle;
    let opaque = colour_from(&functions, &[x0, y0], space, colouring.into).a >= 1.0;

    // `ShadingProgram` is §7.10.5's function lowered to instructions a device evaluates, and a
    // device evaluating it produces the colour and nothing else. That is the whole of what is
    // asked of it: §10.5's function is applied to the finished pixel by the display list's
    // transfer channel, not to the colours a shading makes (see [`Colouring`]).
    //
    // A device evaluating the program samples each pixel once, at its centre; a shading that
    // asks for Table 77's filter is given the lattice instead, which [`FunctionColours`] filters.
    let program = if filtered {
        None
    } else {
        device_program(&functions, space, colouring.into, rectangle)
    };

    let cell_cost = cell_cost(&functions, space, filtered);
    Ok(ShadingKind::Sampled {
        domain: rectangle,
        source: pdf_render::DeferredColours::new(Arc::new(FunctionColours {
            functions,
            space: space.clone(),
            into: colouring.into.clone(),
            domain: rectangle,
            opaque,
            filtered,
            cell_cost,
        })),
        program,
    })
}

/// The same colours as a program a device can evaluate, or `None` — and every `None` here is a
/// page that draws exactly as it did before ADR 0376, from the grid above.
///
/// **This is where the two paths are made to answer the same question**, and each condition is
/// a place they would otherwise part. The device is handed a list, a domain rectangle and a
/// `Range`; the producer above evaluates the same function and then converts its outputs to a
/// device colour. So the device path is available exactly where that conversion is nothing:
///
/// - **One function, not a group.** §7.10.5.3's `/Function` may be `n` functions of one output
///   each instead of one of `n`. Both are drawn by the producer; only the second is a single
///   program, and stitching `n` programs into one is arithmetic this tree would be inventing.
/// - **§11.4.7's ordinary compositing target** ([`Compositing::Device`]). A `/Luminosity` mask
///   group weighs the colour into ink and a four-component page paints half of a `DeviceCMYK`
///   blend; neither is a colour the program's own outputs are.
/// - **`DeviceGray` or `DeviceRGB`.** These are the two spaces where a component *is* a device
///   component: §8.6.4.2 and §8.6.4.3 name no transformation, and [`ColourSpace::to_rgb`]'s
///   arms for them are the identity plus the unit-interval clamp below. Every other space —
///   `DeviceCMYK` included, which ADR 0263 converts through §10.4.2.5 — is a conversion, and a
///   conversion is not something to restate in a shader.
/// - **A `/Range` of the space's own width.** §7.10.5.3 makes `/Range` required for a type 4
///   function and makes a count that differs from the outputs an error; a width that differs
///   from the space's would make the colour a different colour.
///
/// The bounds handed over are each intersected with `[0, 1]`, which is not a narrowing: the
/// producer clips to `/Range` (§7.10.1) and then [`ColourSpace::to_rgb`] clamps each component
/// to the unit interval, and clamping into `[lo, hi]` and then into `[0, 1]` is clamping into
/// the intersection. §8.7.4.5.2's Table 78 explicitly allows a wider declared range — "\[i]f the
/// value returned by the function for a given colour component is out of range, it shall be
/// adjusted to the nearest valid value" — so a document that declares one keeps drawing, on
/// either path, with the same arithmetic.
fn device_program(
    functions: &[Function],
    space: &ColourSpace,
    into: &Conversion,
    rectangle: [f32; 4],
) -> Option<pdf_render::ShadingProgram> {
    if *into.target() != Compositing::Device {
        return None;
    }
    // §8.6.5.9's black point is deliberately *not* a fourth condition, and the `range` below is
    // why: this program is built only for `DeviceGray` and `DeviceRGB`, and compensation moves
    // no colour of either — `ColourSpace::to_rgb_at` applies it in the `Icc` arm alone. A
    // condition here would refuse a device path on a parameter that cannot change its answer.
    let [function] = functions else {
        return None;
    };
    let bounds = function.range_bounds()?;
    // A bound that is not an interval of numbers is not a clip a device can apply, and the
    // producer's own `clamp` would answer something a reader would have to derive.
    let clip = |index: usize| -> Option<[f32; 2]> {
        let (low, high) = bounds.get(index).copied()?;
        (low.is_finite() && high.is_finite() && low <= high)
            .then(|| [low.clamp(0.0, 1.0), high.clamp(0.0, 1.0)])
    };
    let range = match (space, bounds.len()) {
        (ColourSpace::Gray, 1) => pdf_render::ProgramRange::Gray(clip(0)?),
        (ColourSpace::Rgb, 3) => pdf_render::ProgramRange::Rgb([clip(0)?, clip(1)?, clip(2)?]),
        _ => return None,
    };
    Some(pdf_render::ShadingProgram::new(
        function.device_program(rectangle)?,
        range,
    ))
}

/// ISO 32000-2 §8.7.4.5.2's function of two variables, evaluated at the grid a device asks.
///
/// > In Type 1 (function-based) shadings, the colour at every point in the domain is defined
/// > by a specified mathematical function.
///
/// *Every point* has no resolution, so the display list carries this — the function group,
/// the colour space and the compositing target, everything an evaluation needs and nothing
/// borrowed from the document — and a backend asks for the grid its device wants through
/// `pdf_render::ColoursAtDeviceScale`. Self-contained for ADR 0210's reason: `Document`
/// caches behind `RefCell` and is not `Sync`, and a display list is drawn on every core.
struct FunctionColours {
    /// The shading's `/Function` group: one 2-in n-out function, or n 2-in 1-out ones —
    /// shared with the [`Cache`]'s memo, which is why it is an `Arc`.
    functions: Arc<[Function]>,
    /// The shading's colour space, resolved when the shading was built.
    space: ColourSpace,
    /// How the colours are converted: the target (ADR 0220) and §8.6.5.9's black point.
    into: Conversion,
    /// The domain rectangle the grid covers, as `[x0, x1, y0, y1]`.
    domain: [f32; 4],
    /// Whether every colour the space can produce is opaque; see `function_based`.
    opaque: bool,
    /// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias true`: each cell is the mean of the function
    /// at a [`pdf_render::FILTER_SAMPLES`]² lattice of centres inside it rather than its value
    /// at the cell's own centre — ADR 3024's filter, over the footprint of a lattice the device
    /// chose to be its pixels ([`pdf_render::Grid::for_placement`]).
    filtered: bool,
    /// An upper bound on the steps one cell costs: every function's [`Function::evaluation_cost`]
    /// and the space's conversion ([`ColourSpace::evaluation_cost`]), times the filter's
    /// sub-cells where there is one. What [`cells_within_budget`] prices a lattice at.
    cell_cost: u64,
}

impl std::fmt::Debug for FunctionColours {
    /// The shape of the source, never the function's samples: a type 0 function carries its
    /// whole sample stream, and a display list is printed by `Command`'s own derive.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionColours")
            .field("functions", &self.functions.len())
            .field("domain", &self.domain)
            .finish_non_exhaustive()
    }
}

/// A rectangular run of cells of a lattice: which cells of it are actually evaluated.
///
/// `pdf_render::Patch` states the block as a fraction of the domain, because that is the form
/// a device's own rectangle arrives in; this is the same block in cells, cut against the
/// lattice `cells_within_budget` settled on. The two are separate types on purpose — the
/// budget is this device's answer to §10.7.3's "internal limits" and no caller can name the
/// lattice before it has been applied.
#[derive(Debug, Clone, Copy)]
struct Block {
    /// The lattice the cells sit on. **What decides a cell's centre**, whatever the block is.
    lattice: pdf_render::Grid,
    /// The block's first column and row within that lattice.
    origin: (u32, u32),
    /// The block's own extent in cells, at least one each way.
    extent: pdf_render::Grid,
}

/// The cells of a `cells`-wide axis that the fraction `low..=high` of it needs.
///
/// Snapped outward to whole cells — a cell partly covered is a cell that has to be
/// evaluated — and then one cell further on each side, which is `Patch::within`'s stated
/// margin for the bilinear filter both backends read the grid with. The whole axis where the
/// fraction is not one: a caller that cannot say what the target reaches gets what every
/// caller got before ADR 0408.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::arithmetic_side_effects,
    reason = "each product is a fraction of 0..=1 times a cell count bounded by \
              MAX_FUNCTION_CELLS, and the rounding is done in i64 — which no u32 can \
              overflow — before it is clamped into the 0..=cells a u32 holds"
)]
fn cells_touched(low: f32, high: f32, cells: u32) -> (u32, u32) {
    if !low.is_finite() || !high.is_finite() || high < low || cells == 0 {
        return (0, cells);
    }
    let at = |value: f32, round: fn(f32) -> f32| round(value * cells as f32) as i64;
    let first = (at(low, f32::floor) - 1).clamp(0, i64::from(cells) - 1) as u32;
    let last = (at(high, f32::ceil) + 1).clamp(0, i64::from(cells)) as u32;
    (first, last.max(first.saturating_add(1)))
}

impl Block {
    /// The cells of `lattice` that `within` touches, with the filter margin `Patch` asks for.
    fn of(lattice: pdf_render::Grid, within: [f32; 4]) -> Self {
        let (left, right) = cells_touched(within[0], within[1], lattice.width);
        let (top, bottom) = cells_touched(within[2], within[3], lattice.height);
        Self {
            lattice,
            origin: (left, top),
            extent: pdf_render::Grid {
                width: right.saturating_sub(left).max(1),
                height: bottom.saturating_sub(top).max(1),
            },
        }
    }

    /// The part of `domain` this block covers, in the shading's own coordinates.
    ///
    /// A block that reaches an edge of the lattice takes the domain's own bound there rather
    /// than computing one: `x0 + 1.0 * (x1 - x0)` is not `x1` in `f32` for most pairs, and an
    /// unclipped grid has to be placed by exactly the numbers it was placed by before.
    fn covers(&self, domain: [f32; 4]) -> [f32; 4] {
        #[expect(
            clippy::cast_precision_loss,
            reason = "cell indices are bounded by MAX_FUNCTION_CELLS"
        )]
        fn edge(index: u32, cells: u32, low: f32, high: f32) -> f32 {
            if index == 0 {
                return low;
            }
            if index >= cells {
                return high;
            }
            low + (index as f32 / cells.max(1) as f32) * (high - low)
        }

        let [x0, x1, y0, y1] = domain;
        let (left, top) = self.origin;
        [
            edge(left, self.lattice.width, x0, x1),
            edge(
                left.saturating_add(self.extent.width),
                self.lattice.width,
                x0,
                x1,
            ),
            edge(top, self.lattice.height, y0, y1),
            edge(
                top.saturating_add(self.extent.height),
                self.lattice.height,
                y0,
                y1,
            ),
        ]
    }
}

impl FunctionColours {
    /// One row of the block, at the cell centres §10.7.4's half-pixel rule puts them at.
    ///
    /// A row is the parallel unit as well as the serial one, so that the two paths run the
    /// same arithmetic in the same order and a raster cannot depend on how many threads drew
    /// it. Each call brings its own [`Components`] and reuses it across the row.
    ///
    /// **The centre is taken from the cell's index in the lattice, never in the block.** That
    /// one line is what makes the clip exact: cell `(i, j)` of the lattice is the same
    /// coordinate, in the same `f32` bits, whether the block is the whole grid or a corner of
    /// it. ADR 0408.
    fn row(&self, row: usize, block: Block, out: &mut [Color]) {
        let [x0, x1, y0, y1] = self.domain;
        #[expect(
            clippy::cast_precision_loss,
            reason = "cell indices are bounded by MAX_FUNCTION_CELLS, far inside f32's \
                      exact integer range"
        )]
        let centre = |index: u32, cells: u32| -> f32 {
            (2.0 * index as f32 + 1.0) / (2.0 * cells.max(1) as f32)
        };
        let row = block
            .origin
            .1
            .saturating_add(u32::try_from(row).unwrap_or(u32::MAX));
        let mut scratch = Components::default();
        if self.filtered {
            self.filtered_row(row, block, out, &mut scratch);
            return;
        }
        let y = y0 + centre(row, block.lattice.height) * (y1 - y0);
        for (column, cell) in out.iter_mut().enumerate() {
            let column = block
                .origin
                .0
                .saturating_add(u32::try_from(column).unwrap_or(u32::MAX));
            let x = x0 + centre(column, block.lattice.width) * (x1 - x0);
            *cell = colour_into(
                &self.functions,
                &[x, y],
                &self.space,
                &self.into,
                &mut scratch,
            );
        }
    }

    /// [`Self::row`] under ADR 3024's filter: each cell the mean of the function at the centres
    /// of a [`pdf_render::FILTER_SAMPLES`]² lattice of sub-cells, the box over the cell's
    /// footprint that `pdf_render::ShadingRaster` takes over a device pixel for the other kinds.
    ///
    /// The mean is of the converted colour, as the device's would be: the filter is applied to
    /// what the pixel shows, and a function whose components are not the device's would
    /// otherwise be averaged in a space the pixel never holds.
    #[expect(
        clippy::cast_precision_loss,
        reason = "cell and sub-cell indices are bounded by MAX_FUNCTION_CELLS times \
                  FILTER_SAMPLES, far inside f32's exact integer range"
    )]
    fn filtered_row(&self, row: u32, block: Block, out: &mut [Color], scratch: &mut Components) {
        let [x0, x1, y0, y1] = self.domain;
        let n = u32::from(pdf_render::FILTER_SAMPLES);
        // The sub-cell's centre, as a fraction of the domain: cell `index` of `cells` divided
        // `n` ways, and the centre of its `sub`th part.
        let at = |index: u32, sub: u32, cells: u32| -> f32 {
            let fine = index.saturating_mul(n).saturating_add(sub);
            (2.0 * fine as f32 + 1.0) / (2.0 * cells.max(1).saturating_mul(n) as f32)
        };
        let weight = 1.0 / n.saturating_mul(n) as f32;
        for (column, cell) in out.iter_mut().enumerate() {
            let column = block
                .origin
                .0
                .saturating_add(u32::try_from(column).unwrap_or(u32::MAX));
            let mut sum = Color::TRANSPARENT;
            for sub_y in 0..n {
                let y = y0 + at(row, sub_y, block.lattice.height) * (y1 - y0);
                for sub_x in 0..n {
                    let x = x0 + at(column, sub_x, block.lattice.width) * (x1 - x0);
                    let colour =
                        colour_into(&self.functions, &[x, y], &self.space, &self.into, scratch);
                    // Premultiplied, so that a translucent sample weighs by what it covers.
                    sum.r += colour.r * colour.a;
                    sum.g += colour.g * colour.a;
                    sum.b += colour.b * colour.a;
                    sum.a += colour.a;
                }
            }
            *cell = if sum.a > 0.0 {
                Color {
                    r: sum.r / sum.a,
                    g: sum.g / sum.a,
                    b: sum.b / sum.a,
                    a: sum.a * weight,
                }
            } else {
                Color::TRANSPARENT
            };
        }
    }
}

impl pdf_render::ColoursAtDeviceScale for FunctionColours {
    /// The function evaluated at each cell's centre, over the block the target can sample.
    ///
    /// The centre is §10.7.4's rule for reading a raster back — "the point whose coordinate
    /// values have fractional parts of one-half" — applied in the writing direction: when the
    /// grid is the device's own, each device pixel then carries the function's value at that
    /// pixel's centre, which is as close to "the colour at every point" as a raster gets.
    ///
    /// Row by row, and the rows across rayon's pool where [`rows_in_parallel`] says so. ADR 0364
    /// has the measurement; what it cost to divide is one pass filling the grid before writing it,
    /// because a slice has to exist before it can be handed out in pieces. That is a memset
    /// against the function evaluations it carries, and it is not measurable beside them.
    ///
    /// **The budget is applied to the lattice and not to the block**, which is the one place a
    /// reader might expect the opposite. Bounding the block would be bounding the work; bounding
    /// the lattice is bounding *where the samples fall*, and a magnified page has to keep the
    /// lattice it would have had unclipped or the clip stops being exact. It costs nothing —
    /// the block is never larger — and it leaves a magnified shading exactly as coarse as it
    /// was before, which is a fidelity question ADR 0408 section 6 keeps separate from this one.
    fn colours(&self, patch: pdf_render::Patch) -> ColourGrid {
        let block = Block::of(
            cells_within_budget(patch.grid, self.cell_cost),
            patch.within,
        );
        let width = block.extent.width as usize;
        let total = width.saturating_mul(block.extent.height as usize);
        let mut pixels = vec![Color::TRANSPARENT; total];

        if rows_in_parallel(total) {
            pixels
                .par_chunks_mut(width.max(1))
                .enumerate()
                .for_each(|(row, out)| self.row(row, block, out));
        } else {
            for (row, out) in pixels.chunks_mut(width.max(1)).enumerate() {
                self.row(row, block, out);
            }
        }

        ColourGrid {
            width: block.extent.width,
            height: block.extent.height,
            pixels: pixels.into(),
            covers: block.covers(self.domain),
        }
    }

    fn is_opaque(&self) -> bool {
        self.opaque
    }
}

/// Whether a grid of `cells` is worth dividing across rayon's pool.
///
/// **This is rasterisation-side work and not interpretation.** Interpreting a content stream
/// is sequential by construction — each operator reads the graphics state the one before it
/// left — so nothing in `content.rs` is a candidate for a pool. A grid of cells is the
/// opposite shape and is the shape `image::band_pixels` already divides: each cell is a pure
/// function of its own two coordinates, so a row boundary changes which thread computes a
/// value and never which value is computed. That is `doc/habits.md`'s question — *what does
/// a parallel unit's answer depend on* — answered before the division rather than after.
///
/// Two conditions, both measured (ADR 0364):
///
/// - **A grid smaller than [`PARALLEL_CELLS`] stays on one thread.** A shading covering a
///   swatch resolves to a few hundred cells, and a fork-join round trip costs more than the
///   evaluations it divides.
/// - **A caller already on a rayon worker keeps the grid**, which is `colour::ink_search::build_ink_table`'s
///   rule for a different reason. `render-cpu` splits a page into strips across the pool and
///   builds this shading's pattern inside each; dividing again would fork a job per strip into
///   a pool with no idle thread to take it, and the page is already using every core.
fn rows_in_parallel(cells: usize) -> bool {
    cells >= PARALLEL_CELLS
        && rayon::current_num_threads() >= 2
        && rayon::current_thread_index().is_none()
}

/// The smallest grid worth evaluating on more than one thread.
///
/// A 64×64 tile, and **it was chosen against the clock rather than with it**. In wall clock the
/// division wins at every size measured — 600 renders of one type 4 program, at load 4.5 on this
/// machine's 24 cores, went 0.419 s → 0.194 at 400 cells and 45.778 → 18.561 at 40 000 — so a
/// threshold read off that column alone would be zero. The column it is read off instead is
/// processor time: at 400 cells the division buys 1.0 s of clock for **5.6×** the processor time
/// (2.061 s of user time against 8.696 + 2.927), and it buys that only where there is an idle core
/// to spend it on. Re-run at load 45 the 4096-cell arm read 9.145 s serial against **11.944 s**
/// divided, the division losing outright. A viewer is not the only thing on a person's machine and
/// a page may hold many shadings where the measurement held one, so below a tile the grid is a few
/// milliseconds of work and stays where it is. ADR 0364 has the whole table.
const PARALLEL_CELLS: usize = 1 << 12;

/// The grid a request will actually be answered at: no finer than asked, no more than fits.
///
/// The request is a number a magnification controls, so [`MAX_FUNCTION_CELLS`] bounds it
/// the way `image::PREFER_DEVICE_SCALE_ABOVE` bounds a deferred mask — halving both axes until the
/// product fits, so the grid keeps the shape of the request. [`MAX_SHADING_STEPS`] bounds the
/// same product priced at `cell_cost` steps a cell, by the same halving (ADR 5688).
fn cells_within_budget(grid: pdf_render::Grid, cell_cost: u64) -> pdf_render::Grid {
    let mut cells = pdf_render::Grid {
        width: grid.width.max(1),
        height: grid.height.max(1),
    };
    let most = MAX_FUNCTION_CELLS.min(
        MAX_SHADING_STEPS
            .checked_div(cell_cost)
            .unwrap_or(MAX_SHADING_STEPS),
    );
    while u64::from(cells.width).saturating_mul(u64::from(cells.height)) > most
        && (cells.width > 1 || cells.height > 1)
    {
        cells.width = (cells.width / 2).max(1);
        cells.height = (cells.height / 2).max(1);
    }
    cells
}

/// What one cell of a function-based shading's lattice costs at most: each function of the group
/// evaluated once and the colour converted once, at every one of the filter's sub-cells where
/// Table 77's `/AntiAlias` asks for it ([`FunctionColours::filtered_row`]).
fn cell_cost(functions: &[Function], space: &ColourSpace, filtered: bool) -> u64 {
    let one = functions
        .iter()
        .map(Function::evaluation_cost)
        .fold(space.evaluation_cost(), u64::saturating_add);
    let samples = if filtered {
        u64::from(pdf_render::FILTER_SAMPLES).pow(2)
    } else {
        1
    };
    one.saturating_mul(samples)
}

/// A `/Matrix` that is present and is not an array of six numbers ([`matrix_of`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the entry is not an array of six numbers")]
pub struct MatrixNotSixNumbers;

/// Reads the matrix the entry `key` of `dict` states: a pattern's `/Matrix` (ISO 32000-2 §8.7.3.1
/// Table 74, §8.7.4.1 Table 75) or a type 1 shading's (§8.7.4.5.2 Table 78). Each table states the
/// entry as
///
/// > An array of six numbers
///
/// with the identity as its default, so an absent entry — or a null one, which §7.3.9 makes the
/// same — is the identity and no repair.
///
/// # Errors
///
/// [`MatrixNotSixNumbers`] where the entry is present and is not an array of exactly six numbers.
/// The file then states no matrix: a member that is no number is not dropped, which would move
/// every member after it one place, and an array of another length is neither cut nor padded.
/// What is read instead, and the class of repair that records it, is the caller's, which knows
/// whose entry it is and where the repair belongs (ADR 6398).
pub fn matrix_of(
    document: &Document,
    dict: &Dictionary,
    key: &str,
) -> Result<Transform, MatrixNotSixNumbers> {
    let entry = document.get_key(dict, key);
    if matches!(entry, Object::Null) {
        return Ok(Transform::IDENTITY);
    }
    let items = entry.as_array().ok_or(MatrixNotSixNumbers)?;
    let numbers = items
        .iter()
        .map(|item| document.resolve(item).as_number().map(narrow))
        .collect::<Option<Vec<f32>>>()
        .ok_or(MatrixNotSixNumbers)?;
    let matrix = <[f32; 6]>::try_from(numbers.as_slice()).map_err(|_| MatrixNotSixNumbers)?;
    Ok(Transform::new(
        matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5],
    ))
}

/// A type 1 shading's `/Matrix` (§8.7.4.5.2 Table 78), read by [`matrix_of`]: one that is not six
/// numbers is read as the entry's default, the identity, and logged at the shading's object, or at
/// the file where the shading is written directly in another object (ADR 6398).
fn function_based_matrix(document: &Document, object: &Object, dict: &Dictionary) -> Transform {
    matrix_of(document, dict, "Matrix").unwrap_or_else(|MatrixNotSixNumbers| {
        document.record_repair(
            &crate::repair::SHADING_MATRIX_MALFORMED,
            object
                .as_reference()
                .map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object),
        );
        Transform::IDENTITY
    })
}

fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a shading coordinate outside f32's range is not a coordinate"
    )]
    {
        value as f32
    }
}

#[cfg(test)]
mod tests {
    use pdf_render::Transform;
    use pdf_syntax::{Dictionary, Document, Object, ObjectId};

    use super::{Cache, Colouring};
    use crate::colour::{Compositing, Conversion, DeviceSpots, Plane, device_ink_press};
    use crate::icc::Rendering;

    /// A file of five shadings over shared functions, each spelling its `/Function` one way.
    ///
    /// Every shading states `/DeviceCMYK` by *name*, which [`Cache::built`] does not key, so each
    /// build below goes through the memo of parsed functions and nothing else is remembered.
    ///
    /// - 1: `/Function 2 0 R`, a type 0 function of four outputs (§7.10.2), its samples a stream.
    /// - 3: `/Function [4 0 R 5 0 R 6 0 R 7 0 R]`, one type 2 function per component.
    /// - 9: `/Function 8 0 R`, where object 8 is that same array of four.
    /// - 10: `/Function [8 0 R]`, which names the array as though it were one function.
    fn document() -> Document {
        let shading = |function: &str| {
            format!(
                "<< /ShadingType 2 /ColorSpace /DeviceCMYK /Coords [0 0 100 0] \
                 /Function {function} >>"
            )
        };
        let component =
            |c1: &str| format!("<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [{c1}] /N 1 >>");
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut object = |number: u32, body: &[u8]| {
            bytes.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            bytes.extend_from_slice(body);
            bytes.extend_from_slice(b"\nendobj\n");
        };
        object(1, shading("2 0 R").as_bytes());
        // Two samples of four components each, eight bits a component: cyan rising, black
        // falling, so that the two planes of §11.4.7 make two different ramps of it.
        let mut sampled = b"<< /FunctionType 0 /Domain [0 1] /Range [0 1 0 1 0 1 0 1] \
                            /Size [2] /BitsPerSample 8 /Length 8 >>\nstream\n"
            .to_vec();
        sampled.extend_from_slice(&[0x00, 0x20, 0x40, 0xff, 0xff, 0x20, 0x40, 0x00]);
        sampled.extend_from_slice(b"\nendstream");
        object(2, &sampled);
        object(3, shading("[4 0 R 5 0 R 6 0 R 7 0 R]").as_bytes());
        object(4, component("1").as_bytes());
        object(5, component("0.5").as_bytes());
        object(6, component("0.25").as_bytes());
        object(7, component("0.75").as_bytes());
        object(8, b"[4 0 R 5 0 R 6 0 R 7 0 R]");
        object(9, shading("8 0 R").as_bytes());
        object(10, shading("[8 0 R]").as_bytes());
        bytes.extend_from_slice(b"trailer\n<< /Root 11 0 R >>\n");
        Document::open(bytes).expect("the fixture opens")
    }

    fn reference(number: u32) -> Object {
        Object::Reference(ObjectId {
            number,
            generation: 0,
        })
    }

    /// The black plane of a `DeviceCMYK` group (§11.4.7), which is the conversion a page's
    /// four-component group builds its shadings under a second time.
    fn black_plane() -> Conversion {
        Conversion::new(
            Compositing::Subtractive(Plane::Black, device_ink_press(), DeviceSpots::default()),
            Rendering::default(),
        )
    }

    /// The memo hands the second conversion's build the functions the first parsed, and that
    /// build is the one a cache that never saw the first makes — bit for bit, on both.
    #[test]
    fn a_function_parsed_under_one_conversion_builds_what_a_parse_builds_under_another() {
        let document = document();
        let resources = Dictionary::default();
        let device = Conversion::device();
        let black = black_plane();
        let mut cache = Cache::default();
        for (number, groups) in [(1, 1), (3, 2), (9, 3)] {
            let mut built = Vec::new();
            for into in [&device, &black] {
                let colouring = Colouring::new(None, into);
                let memoised = cache
                    .build(
                        &document,
                        &reference(number),
                        &resources,
                        Transform::IDENTITY,
                        colouring,
                    )
                    .expect("builds");
                let fresh = Cache::default()
                    .build(
                        &document,
                        &reference(number),
                        &resources,
                        Transform::IDENTITY,
                        colouring,
                    )
                    .expect("builds");
                assert_eq!(memoised.shading, fresh.shading, "shading {number}");
                built.push(memoised.shading);
            }
            assert_ne!(
                built[0], built[1],
                "shading {number}: the two planes make two ramps, so the conversion is still asked"
            );
            assert_eq!(
                cache.functions.groups.len(),
                groups,
                "after shading {number}"
            );
        }
    }

    /// `/Function 8 0 R` and `/Function [8 0 R]` are two questions, and the second is refused by
    /// §7.10.1's own rule that a function is a dictionary or a stream: object 8 is an array.
    #[test]
    fn a_reference_to_an_array_is_not_an_array_of_one_reference() {
        let document = document();
        let resources = Dictionary::default();
        let device = Conversion::device();
        let colouring = Colouring::new(None, &device);
        let mut cache = Cache::default();
        cache
            .build(
                &document,
                &reference(9),
                &resources,
                Transform::IDENTITY,
                colouring,
            )
            .expect("the array object is a group of four");
        assert!(
            cache
                .build(
                    &document,
                    &reference(10),
                    &resources,
                    Transform::IDENTITY,
                    colouring
                )
                .is_err(),
            "an array named as one function was answered with the group the array makes"
        );
    }

    /// A group the bound will not hold is parsed for the build that asked and not kept.
    #[test]
    fn a_group_past_the_bound_is_parsed_and_not_kept() {
        let document = document();
        let resources = Dictionary::default();
        let device = Conversion::device();
        let colouring = Colouring::new(None, &device);
        let mut cache = Cache::default();
        cache.functions.limit = 1;
        let shaded = cache
            .build(
                &document,
                &reference(1),
                &resources,
                Transform::IDENTITY,
                colouring,
            )
            .expect("builds");
        let fresh = Cache::default()
            .build(
                &document,
                &reference(1),
                &resources,
                Transform::IDENTITY,
                colouring,
            )
            .expect("builds");
        assert_eq!(shaded.shading, fresh.shading);
        assert!(cache.functions.groups.is_empty());
        assert_eq!(cache.functions.held, 0);
    }

    /// Table 77's `/BBox` is "[a]n array of four numbers giving the left, bottom, right, and top
    /// coordinates": each is told by its place, so four numbers behind an element that is none
    /// state no box, and the shading is not clipped to one.
    #[test]
    fn a_box_with_an_element_that_is_no_number_states_none() {
        let bytes = b"%PDF-1.7\n1 0 obj\n<< /ShadingType 2 /BBox [/x 1 2 3 4] >>\nendobj\n\
            2 0 obj\n<< /ShadingType 2 /BBox [1 2 3 4] >>\nendobj\n\
            trailer\n<< /Root 1 0 R >>\n";
        let document = Document::open(bytes.to_vec()).expect("the fixture opens");
        assert_eq!(super::bbox_of(&document, &reference(1)), None);
        assert_eq!(
            super::bbox_of(&document, &reference(2)),
            Some([1.0, 2.0, 3.0, 4.0])
        );
    }

    /// Table 79's `/Coords` is "An array of four numbers" and Table 80's "An array of six numbers":
    /// an array of that length with an element that is no number states no axis and no circles, and
    /// is refused as a short one is.
    #[test]
    fn coords_with_an_element_that_is_no_number_are_malformed() {
        let shading = |kind: u8, coords: &str| {
            format!(
                "<< /ShadingType {kind} /ColorSpace /DeviceRGB /Coords [{coords}] \
                 /Function << /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >> >>"
            )
        };
        let stated = [
            shading(2, "0 0 null 1"),
            shading(2, "/x 0 0 1"),
            shading(2, "0 0 1"),
            shading(3, "0 0 1 0 0 /x"),
            shading(3, "0 (x) 1 0 0 2"),
            shading(2, "0 0 1 1"),
            shading(3, "0 0 1 0 0 2"),
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (number, body) in stated.iter().enumerate() {
            bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", number + 1).as_bytes());
        }
        bytes.extend_from_slice(b"trailer\n<< /Root 9 0 R >>\n");
        let document = Document::open(bytes).expect("the fixture opens");
        for (number, body) in (1_u32..).zip(&stated) {
            let built = super::build(
                &document,
                &reference(number),
                &Dictionary::new(),
                Transform::IDENTITY,
            );
            assert_eq!(
                matches!(built, Err(super::ShadingError::Malformed { .. })),
                number <= 5,
                "{body}"
            );
            assert_eq!(built.is_ok(), number > 5, "{body}");
        }
    }

    /// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias` asks to "filter the shading function", so
    /// [`super::filters`] holds where it is true over a function — every type 2, and a mesh only
    /// where it states `/Function` — and not where it is false, absent or over a mesh of colours.
    #[test]
    fn anti_alias_asks_for_a_filter_only_where_there_is_a_function_to_filter() {
        let axial = |entry: &str| {
            format!(
                "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 1 0] {entry} \
                 /Function << /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >> >>"
            )
        };
        let mesh = |entry: &str| {
            format!(
                "<< /ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 \
                 /BitsPerComponent 8 /BitsPerFlag 8 /Decode [0 1 0 1 0 1] /AntiAlias true \
                 {entry} /Length 0 >>\nstream\n\nendstream"
            )
        };
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (number, body) in [
            axial("/AntiAlias true"),
            axial(""),
            axial("/AntiAlias false"),
            mesh("/Function << /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >>"),
            mesh(""),
        ]
        .iter()
        .enumerate()
        {
            bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", number + 1).as_bytes());
        }
        bytes.extend_from_slice(b"trailer\n<< /Root 9 0 R >>\n");
        let document = Document::open(bytes).expect("the fixture opens");
        let asked: Vec<bool> = (1..=5)
            .map(|number| super::filters(&document, &reference(number)))
            .collect();
        assert_eq!(asked, [true, false, false, true, false]);
    }

    /// ISO 32000-2 §8.7.4.5.2 Table 78 states a type 1 shading's `/Matrix` as "an array of six
    /// numbers" whose default is the identity. One with a member that is no number, one of five
    /// numbers and one that is no array state no matrix: each is read as the default — not as the
    /// numbers left once a member is dropped, which moves every member after it one place — and
    /// logged at the shading's object. An absent `/Matrix` is the default itself, and logs nothing.
    #[test]
    fn a_function_based_matrix_that_is_not_six_numbers_is_the_identity_and_logged() {
        let function_based = |entry: &str| {
            format!("<< /ShadingType 1 /ColorSpace /DeviceGray {entry} /Function 6 0 R >>")
        };
        let mut bytes = b"%PDF-1.7\n".to_vec();
        for (number, body) in [
            function_based("/Matrix [2 0 0 /X 2 0 0]"),
            function_based("/Matrix [2 0 0 2 0]"),
            function_based("/Matrix 2"),
            function_based("/Matrix [2 0 0 2 0 0]"),
            function_based(""),
            "<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1] /Length 7 >>\nstream\n{ pop }\n\
             endstream"
                .to_owned(),
        ]
        .iter()
        .enumerate()
        {
            bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", number + 1).as_bytes());
        }
        bytes.extend_from_slice(b"trailer\n<< /Root 9 0 R >>\n");
        let document = Document::open(bytes).expect("the fixture opens");
        let read = |number: u32| {
            super::build(
                &document,
                &reference(number),
                &Dictionary::new(),
                Transform::IDENTITY,
            )
            .expect("builds")
            .shading
            .transform
        };
        // The fixture has no cross-reference table, so the log holds `pdf_syntax`'s repair of
        // that as well; only this crate's family is the subject here.
        let logged = || -> Vec<_> {
            document
                .repairs()
                .into_iter()
                .filter(|repair| repair.class.name.starts_with("colour/"))
                .map(|repair| (repair.class.name, repair.at))
                .collect()
        };
        assert_eq!(read(4), Transform::new(2.0, 0.0, 0.0, 2.0, 0.0, 0.0));
        assert_eq!(read(5), Transform::IDENTITY);
        assert_eq!(logged(), []);
        for number in 1..=3 {
            assert_eq!(read(number), Transform::IDENTITY, "shading {number}");
        }
        let at = |number| pdf_syntax::Site::Object(ObjectId::new(number, 0));
        let malformed = crate::repair::SHADING_MATRIX_MALFORMED.name;
        assert_eq!(logged(), [1, 2, 3].map(|number| (malformed, at(number))));
        let matrix = |number| {
            let dict = super::dictionary_of(&document, &reference(number)).expect("a dictionary");
            super::matrix_of(&document, &dict, "Matrix")
        };
        assert_eq!(matrix(1), Err(super::MatrixNotSixNumbers));
        assert_eq!(matrix(5), Ok(Transform::IDENTITY));
    }
}
