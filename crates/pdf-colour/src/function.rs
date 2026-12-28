//! PDF functions.
//!
//! A function maps *m* numbers to *n* numbers, and PDF uses them wherever a value has to
//! vary continuously: the colour along a shading, the tint transform of a `Separation`
//! space, a transfer function, a soft mask's alpha. They are the prerequisite for
//! shadings, which is why they live here rather than inside them.
//!
//! Four kinds exist and all four are used in practice. Sampled functions (type 0) are the
//! most common by some margin, exponential (2) next, then stitching (3), then the
//! PostScript calculator (4).
//!
//! # Everything is clamped, twice
//!
//! The specification requires inputs to be clipped to `/Domain` and outputs to `/Range`
//! before and after evaluation. That is not defensive tidiness — it is what keeps a
//! malformed or hostile function from producing infinities and `NaN`s that then propagate
//! into geometry. Every constructor here records those bounds and every evaluation applies
//! them.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use pdf_render::{ProgramOperator, ProgramStep};
use pdf_syntax::{Allowance, Cut, Dictionary, Document, Object, ObjectId, Site};

mod cubic_spline;
mod watch;

pub use watch::{Watched, watching};

/// Most values a function may take or return — the *dimensionality*, m and n.
///
/// The specification sets no limit. This one bounds what a single evaluation can allocate
/// and is far above any real function: colour spaces top out at a handful of components.
///
/// **It is not a bound on §7.10.4's k**, and applying it to one cost this tree four shadings
/// in a real document; [`MAX_FUNCTIONS`] is that bound and says why the two are different.
pub const MAX_VALUES: usize = 64;

/// How many functions the tree one call into the parser builds may stand for, and therefore
/// §7.10.4's largest k.
///
/// §7.10.4's Table 41 makes `/Functions` "\[a]n array of k , 1-input functions that shall make
/// up the stitching function" and bounds k **nowhere**: the only value it singles out is the
/// small one, "\[t]he value of k may be 1". A 256-stop gradient is written as k = 255, and
/// `2750009.pdf` in the `SafeDocs` sample is exactly that — four shadings, 255 subfunctions
/// apiece, refused whole because [`MAX_VALUES`] was being read as a bound on k when its own
/// documentation says it bounds a component count. §7.10.4 settles that from the other side
/// too: a type 3 function's "Domain shall be of size 2 (that is, 𝑚  =  1 )", so the quantity
/// `MAX_VALUES` bounds is *fixed at one* here while k is free.
///
/// So the bound is a resource budget rather than a reading of the clause, which
/// `CLAUDE.md`'s third principle requires of pathological content. It is a budget for the
/// whole tree one root builds, not a per-array limit, because a bound on breadth alone
/// leaves `breadth ^ depth` reachable. 4096 is sixteen times the largest k seen in a real
/// file, and a `Function` is 128 bytes on this target, so the ceiling is 512 KiB of
/// `Function` values for one shading — checked by `tests/hostile_functions.rs` rather than
/// recalled.
///
/// **That price is of the functions and not of what they hold**: a type 0 function's samples
/// and a type 4 function's program are their own allocations, and [`MAX_HELD_VALUES`] is the
/// bound on those, over the same tree (ADR 5686).
///
/// **It counts the tree and not the objects.** A member named again is built once and shared, and
/// what it is charged is every function its own tree holds (`Extent::functions`): a file's
/// functions are a graph, whose tree eight objects can make of 500^8 leaves, and what walks a
/// built function walks the tree. So a walk over one visits at most this many (ADR 9540).
pub const MAX_FUNCTIONS: usize = 4096;

/// How many numbers the functions one root builds may hold between them: samples, spline
/// coefficients and program instructions, each one `f32` or one instruction.
///
/// Twice the most samples one type 0 function admits (`MAX_SAMPLES`, 2^22), because a function
/// at that limit read under `/Order 3` holds a coefficient table of the same size beside its
/// samples — so the largest single function the parser admits fits, and the tree of it is held
/// to what that one function costs, 32 MiB of `f32`. Charged before each table is reserved, so
/// a tree that would pass it is refused before it allocates (review 2495's L02, ADR 5686). A
/// member the tree names twice by reference is built once and shared (`Budget::built`), so
/// it is charged once: the bound is on what the tree holds, not on how often it is named.
pub const MAX_HELD_VALUES: usize = 1 << 23;

/// The most inputs a type 0 function may interpolate between samples along: the inputs whose
/// `/Size` is two or more.
///
/// ISO 32000-2 §7.10.2's multilinear interpolation of m inputs reads the 2^m samples at the
/// corners of the cell an input falls in, and Table 39 bounds m nowhere; a `/Size` entry of 1
/// adds no sample and no interpolation, so it is free, and only the inputs with a size of two
/// or more cost a doubling. Sixteen is the most input channels ICC.1's `mAB` colour lookup
/// table can state (its grid-point array has sixteen entries), the widest table any colour
/// standard writes, and 2^16 corners is a cost an evaluation can pay per cell of a shading
/// under `Function::evaluation_cost`'s price; past it the function is refused by name rather
/// than evaluated for hours (review 2495's L01, ADR 5685).
pub const MAX_INTERPOLATED_INPUTS: usize = 16;

/// The most bytes a type 4 program's stream may decode to.
///
/// The program is compiled to at most `MAX_INSTRUCTIONS` (2^16) instructions, and sixteen bytes
/// an instruction is room for the longest operand any producer writes with its white space and
/// a comment beside it. Decoded under this rather than under the document's gibibyte, so a
/// stream that inflates past it is refused before it is inflated (review 2495's L03, ADR 5687).
const MAX_PROGRAM_BYTES: usize = 1 << 20;

/// How deep §7.10.4's stitching functions nest, on the way in and on the way out.
///
/// Nesting is legal — a subfunction may itself be a stitching function — and the standard bounds it
/// nowhere, so a `/Functions` array naming its own object recurses for ever. That is not
/// hypothetical: a 720-byte document doing it overflows the stack of a reader with no bound (ADR
/// 0261), and `tests/hostile_functions.rs` is the regression test `CLAUDE.md` requires of a
/// crasher.
///
/// It holds for the built function whatever order its members were built in: a shared member brings
/// its height (`Extent::height`) to where it is named again, so no walk of a built function, and
/// no evaluation of one, recurses deeper than this.
const MAX_STITCH_DEPTH: usize = 8;

pdf_syntax::bound_classes! {
    /// Functions built under one root, stitched ones included (§7.10.4).
    FUNCTION_TREE_FUNCTIONS = "colour/function-tree-functions",
        "functions built, per function tree one root names",
        "the function tree is refused whole, and what it colours is drawn as the reader draws \
         an unusable function";
    /// Samples, coefficients and instructions held under one root (§7.10.2, §7.10.5).
    FUNCTION_TREE_VALUES = "colour/function-tree-values",
        "samples, spline coefficients and program instructions, per function tree one root names",
        "the function tree is refused whole, and what it colours is drawn as the reader draws \
         an unusable function";
    /// Bytes one §7.10.5 program's stream decodes to ([`MAX_PROGRAM_BYTES`]).
    FUNCTION_PROGRAM_BYTES = "colour/function-program-bytes",
        "decoded bytes, per type 4 program",
        "the program is refused, since a prefix of a program is a different program, and what it \
         colours is drawn as the reader draws an unusable function";
    /// Instructions one §7.10.5 program compiles to ([`MAX_INSTRUCTIONS`]).
    FUNCTION_PROGRAM_INSTRUCTIONS = "colour/function-program-instructions",
        "instructions, per type 4 program",
        "the program is refused at the first instruction past the bound, and what it colours is \
         drawn as the reader draws an unusable function";
}

/// What one call into the parser may spend, shared by every function it builds.
///
/// Threaded rather than counted per array: `/Functions` may hold stitching functions, so the
/// only bound that holds is one on the whole tree. The count is an instance of the one allowance
/// type, scoped to one root's tree (ADR 4394).
struct Budget {
    /// The functions this tree may still build.
    functions: Allowance,
    /// The samples, coefficients and instructions this tree may still hold ([`MAX_HELD_VALUES`]).
    values: Allowance,
    /// How many stitching functions are open above the one being built.
    depth: usize,
    /// Each function already built under this root from an indirect object, by that object, so
    /// that a tree naming one member many times builds it once and shares it — a clone of a
    /// `Function` shares its tables (ADR 5686).
    built: HashMap<ObjectId, Function>,
}

impl Budget {
    /// A fresh budget for one root.
    fn new() -> Self {
        Self {
            functions: Allowance::new(&FUNCTION_TREE_FUNCTIONS, MAX_FUNCTIONS as u64),
            values: Allowance::new(&FUNCTION_TREE_VALUES, MAX_HELD_VALUES as u64),
            depth: 0,
            built: HashMap::new(),
        }
    }

    /// Charges `count` held values to the budget before they are reserved; past it, the cut is
    /// recorded on `document` and the tree refused.
    fn hold(&mut self, document: &Document, count: usize) -> Result<(), FunctionError> {
        self.values
            .charge(u64::try_from(count).unwrap_or(u64::MAX), Site::WholeFile)
            .map_err(|cut| {
                document.record_cut(cut);
                FunctionError::from(cut)
            })
    }

    /// Admits a function already built under this root where the tree names it again: its whole
    /// tree is charged, its root's charge being [`Function::parse_within`]'s already, and its height
    /// is held to what the depth here leaves (ADR 9540).
    fn admit_again(
        &mut self,
        document: &Document,
        built: &Extent,
        at: Site,
    ) -> Result<(), FunctionError> {
        if self.depth.saturating_add(built.height) > MAX_STITCH_DEPTH {
            return Err(nested_too_deep());
        }
        self.charge(document, built.functions.saturating_sub(1), at)
    }

    /// How many more functions may be built.
    fn remaining(&self) -> usize {
        usize::try_from(self.functions.remaining()).unwrap_or(usize::MAX)
    }

    /// Charges `count` functions of the tree to the budget; past it, the cut is recorded on
    /// `document` and the tree refused.
    fn charge(&mut self, document: &Document, count: usize, at: Site) -> Result<(), FunctionError> {
        // not a repair: a count of this reader's own functions, which saturates rather than wraps.
        self.functions
            .charge(u64::try_from(count).unwrap_or(u64::MAX), at)
            .map_err(|cut| {
                document.record_cut(cut);
                FunctionError::from(cut)
            })
    }
}

/// The refusal of a tree nested past [`MAX_STITCH_DEPTH`].
fn nested_too_deep() -> FunctionError {
    FunctionError::Malformed {
        detail: format!("stitching functions nested deeper than {MAX_STITCH_DEPTH}"),
    }
}

/// Why a function could not be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FunctionError {
    /// The dictionary does not describe a function this crate implements.
    #[error("function type {kind} is not implemented")]
    UnsupportedType {
        /// The `/FunctionType` that was found.
        kind: i64,
    },
    /// The function is structurally invalid.
    #[error("malformed function: {detail}")]
    Malformed {
        /// What was wrong.
        detail: String,
    },
    /// The tree passed one of this reader's bounds, whose cut is recorded on the document's
    /// channel (review 2495's L08, ADR 5958).
    #[error("the function tree asked for {spent} against this reader's bound {bound} of {limit}")]
    Cut {
        /// The bound's stable name ([`pdf_syntax::BoundClass::name`]).
        bound: &'static str,
        /// How much the tree had asked for when it was refused, the refused charge included.
        spent: u64,
        /// The bound's figure.
        limit: u64,
    },
}

impl From<Cut> for FunctionError {
    fn from(cut: Cut) -> Self {
        Self::Cut {
            bound: cut.bound.name,
            spent: cut.spent,
            limit: cut.limit,
        }
    }
}

impl FunctionError {
    /// The bound of this reader's that refused the function, where one did.
    #[must_use]
    pub fn bound(&self) -> Option<&'static str> {
        match self {
            Self::Cut { bound, .. } => Some(bound),
            Self::UnsupportedType { .. } | Self::Malformed { .. } => None,
        }
    }
}

/// What a §7.10.5.3 program did at run time that the clause makes an error.
///
/// ISO 32000-2 §7.10.5.3:
///
/// > It shall be an error for the number of remaining operands to differ from the number of
/// > output variables specified by Range or for any of them to be objects other than numbers.
///
/// > Implementations of Type 4 functions shall provide a stack with room for at least 100
/// > entries. No implementation shall be required to provide a larger stack, and it shall be an
/// > error to overflow the stack.
///
/// Where the abstract walk proves one of these on every path, [`Function::parse`] refuses the
/// program instead (see `provable_error`); what is left is a program whose error depends on its
/// inputs, and that is decided where it happens. The evaluator still answers — the cell has to
/// hold something — but it records the fault on the function, and [`Function::evaluation_fault`]
/// is how a caller with a report finds it, so that the answer is not drawn as though the program
/// had produced it (trap 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum EvaluationFault {
    /// The program left more or fewer values than `/Range` declares outputs; the evaluator
    /// dropped the extra ones or answered 0 for the missing ones.
    OutputCount,
    /// The program left a boolean where an output belongs; the evaluator read it as 1 or 0.
    NonNumberOutput,
    /// The program overflowed the operand stack; the evaluator dropped what did not fit.
    StackOverflow,
}

impl EvaluationFault {
    /// Every fault, in the order of their bits in [`Faults`].
    const ALL: [Self; 3] = [
        Self::OutputCount,
        Self::NonNumberOutput,
        Self::StackOverflow,
    ];

    /// The first fault, in [`Self::ALL`]'s order, whose bit `bits` holds.
    fn first_of(bits: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|fault| bits & fault.bit() != 0)
    }

    /// This fault's bit in [`Faults`].
    const fn bit(self) -> u8 {
        match self {
            Self::OutputCount => 1,
            Self::NonNumberOutput => 2,
            Self::StackOverflow => 4,
        }
    }
}

impl std::fmt::Display for EvaluationFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::OutputCount => {
                "a type 4 program left a different number of values than /Range declares \
                 (§7.10.5.3)"
            }
            Self::NonNumberOutput => "a type 4 program left a boolean as an output (§7.10.5.3)",
            Self::StackOverflow => "a type 4 program overflowed the operand stack (§7.10.5.3)",
        })
    }
}

/// The [`EvaluationFault`]s a function has met, as bits a shared function can set from any
/// thread.
///
/// Sticky rather than returned, and the reason is where evaluation happens: a shading's grid
/// evaluates a function once per device cell on rayon's threads, deep below any caller that has
/// a report, and a `Result` per cell would be threaded through every colour conversion for a
/// fault no conforming file has. A caller that can report asks once, after it has sampled. The
/// cost on the path that does not fault is one comparison per program (the output count) and the
/// boolean test the outputs were already read through; the store happens only on a fault, and
/// only once per bit, so threads that fault together do not contend on the line.
///
/// **Shared by every clone**, because a clone of a function is the same function of the file: a
/// colour space, a graphics state and a shading are cloned freely, and the instance a caller asks
/// after drawing has to be the instance that evaluated (ADRs 2833, 2848). The same cell is what
/// [`watching`] keeps, so a page's interpreter can ask every type 4 function it parsed without
/// holding the resources that carried them.
#[derive(Debug, Default, Clone)]
struct Faults(Arc<std::sync::atomic::AtomicU8>);

impl Faults {
    fn record(&self, fault: EvaluationFault) {
        use std::sync::atomic::Ordering::Relaxed;
        if self.0.load(Relaxed) & fault.bit() == 0 {
            self.0.fetch_or(fault.bit(), Relaxed);
        }
    }

    fn first(&self) -> Option<EvaluationFault> {
        EvaluationFault::first_of(self.0.load(std::sync::atomic::Ordering::Relaxed))
    }
}

/// A PDF function, ready to evaluate.
#[derive(Debug, Clone)]
pub struct Function {
    /// Input bounds, as pairs. Inputs are clipped to these before anything else.
    domain: Vec<(f32, f32)>,
    /// Output bounds, as pairs. Required for types 0 and 4, optional otherwise.
    range: Option<Vec<(f32, f32)>>,
    kind: Kind,
    /// What evaluating this function has met that §7.10.5.3 calls an error.
    faults: Faults,
    /// The measures of the tree this function is the root of.
    extent: Arc<Extent>,
}

/// The measures of the tree one function is the root of, each taken from its members' own.
///
/// ISO 32000-2 §7.10.4 lets a stitching function name any function, so the functions of a file are
/// a graph and one of them may stand for a tree far larger than the objects that write it. A
/// measure taken by walking the built function visits a shared member once for each path to it; one
/// taken from the members' own measures costs one step for each naming, once, when the function is
/// built — or, for the two that read a type 4 program, when it is first asked. Every clone shares
/// the one `Extent`, so asking again is a load: a `q` counts what a colour space holds, and pays no
/// walk for it (ADR 9540).
#[derive(Debug, Default)]
struct Extent {
    /// The functions of the tree, a member named twice counted twice: at most [`MAX_FUNCTIONS`].
    functions: usize,
    /// How many stitching functions nest in the tree, the root included: at most
    /// [`MAX_STITCH_DEPTH`], and zero for a function of any other type.
    height: usize,
    /// [`Function::held_values`].
    held_values: usize,
    /// [`Function::evaluation_cost`], once asked.
    evaluation_cost: OnceLock<u64>,
    /// [`Function::may_fault`], once asked.
    may_fault: OnceLock<bool>,
}

/// The four function types.
#[derive(Debug, Clone)]
enum Kind {
    /// Type 0: values sampled on a grid, interpolated multilinearly or by a cubic spline.
    ///
    /// Shared rather than boxed, so that a member a tree names twice is one table (ADR 5686).
    Sampled(Arc<Sampled>),
    /// Type 2: `C0 + x^N * (C1 - C0)`.
    Exponential {
        c0: Vec<f32>,
        c1: Vec<f32>,
        exponent: f32,
    },
    /// Type 3: a series of functions covering consecutive sub-domains.
    Stitching {
        functions: Arc<[Function]>,
        bounds: Vec<f32>,
        encode: Vec<(f32, f32)>,
    },
    /// Type 4: a small PostScript expression.
    PostScript(Arc<[Instruction]>),
}

/// A type 0 sampled function.
#[derive(Debug, Clone)]
struct Sampled {
    /// Samples per input dimension.
    size: Vec<usize>,
    /// How many outputs each sample carries.
    outputs: usize,
    /// Sample values, already decoded to their `/Decode` range and flattened.
    ///
    /// Laid out with the first input varying fastest, as the specification requires.
    samples: Vec<f32>,
    /// The function's `/Domain`, which §7.10.2's encoding maps from.
    domain: Vec<(f32, f32)>,
    /// Maps each input from its domain onto sample indices.
    encode: Vec<(f32, f32)>,
    /// How the samples are interpolated between, which Table 39's `/Order` decides.
    interpolation: Interpolation,
}

/// Table 39's `/Order`, as this tree evaluates it.
#[derive(Debug, Clone)]
enum Interpolation {
    /// `/Order 1`, the default, and `/Order 3` where some `/Size` is less than four.
    Multilinear,
    /// `/Order 3`: the tensor-product not-a-knot spline's coefficients, `size[k] + 2` per
    /// dimension, laid out as the samples are (ADR 1636).
    CubicSpline(Vec<f32>),
}

impl Extent {
    /// The measures of a function of this `/Domain`, `/Range` and kind, whose members are measured.
    fn of(domain: &[(f32, f32)], range: Option<&[(f32, f32)]>, kind: &Kind) -> Self {
        let own = match kind {
            Kind::Sampled(sampled) => {
                let coefficients = match &sampled.interpolation {
                    Interpolation::Multilinear => 0,
                    Interpolation::CubicSpline(coefficients) => coefficients.len(),
                };
                sampled.samples.len().saturating_add(coefficients)
            }
            Kind::Exponential { c0, c1, .. } => c0.len().saturating_add(c1.len()),
            Kind::Stitching { bounds, encode, .. } => bounds.len().saturating_add(encode.len()),
            Kind::PostScript(program) => program.len(),
        };
        let own = Self {
            functions: 1,
            held_values: own
                .saturating_add(domain.len())
                .saturating_add(range.map_or(0, <[_]>::len)),
            ..Self::default()
        };
        let Kind::Stitching { functions, .. } = kind else {
            return own;
        };
        let below = functions.iter().map(|member| &member.extent);
        below.fold(Self { height: 1, ..own }, |sum, member| Self {
            functions: sum.functions.saturating_add(member.functions),
            height: sum.height.max(member.height.saturating_add(1)),
            held_values: sum.held_values.saturating_add(member.held_values),
            ..sum
        })
    }
}

impl Function {
    /// Builds a function from a dictionary or stream.
    ///
    /// # Errors
    ///
    /// See [`FunctionError`].
    pub fn parse(document: &Document, object: &Object) -> Result<Self, FunctionError> {
        Self::parse_within(document, object, &mut Budget::new())
    }

    /// The body of [`Self::parse`], carrying the budget every nested function shares.
    fn parse_within(
        document: &Document,
        object: &Object,
        budget: &mut Budget,
    ) -> Result<Self, FunctionError> {
        let at = object.as_reference().map_or(Site::WholeFile, Site::Object);
        budget.charge(document, 1, at)?;
        // A member named again is the member already built: its tables are shared, so it costs
        // this tree the functions it stands for and nothing it holds (review 2495's L02, ADR 5686).
        if let Some(built) = object
            .as_reference()
            .and_then(|id| budget.built.get(&id))
            .cloned()
        {
            budget.admit_again(document, &built.extent, at)?;
            return Ok(built);
        }
        let function = Self::build_within(document, object, budget)?;
        if let Some(id) = object.as_reference() {
            budget.built.insert(id, function.clone());
        }
        Ok(function)
    }

    /// The body of [`Self::parse_within`] for an object this root has not built before.
    fn build_within(
        document: &Document,
        object: &Object,
        budget: &mut Budget,
    ) -> Result<Self, FunctionError> {
        let resolved = document.resolve(object);
        let dict = match &resolved {
            Object::Dictionary(dict) => dict.clone(),
            Object::Stream(stream) => stream.dict.clone(),
            _ => {
                return Err(FunctionError::Malformed {
                    detail: "not a dictionary or stream".to_owned(),
                });
            }
        };

        let domain = pairs(document, &dict, "Domain", MAX_VALUES).ok_or_else(|| {
            FunctionError::Malformed {
                detail: "no /Domain".to_owned(),
            }
        })?;
        let range = pairs(document, &dict, "Range", MAX_VALUES);

        let kind = document.integer_key(&dict, "FunctionType").ok_or_else(|| {
            FunctionError::Malformed {
                detail: "no /FunctionType".to_owned(),
            }
        })?;

        let kind = match kind {
            0 => Kind::Sampled(Arc::new(Self::parse_sampled(
                document,
                &resolved,
                &dict,
                &domain,
                range.as_deref(),
                budget,
            )?)),
            2 => Self::parse_exponential(document, &dict)?,
            3 => Self::parse_stitching(document, &dict, &domain, budget)?,
            4 => Self::parse_postscript(
                document,
                &resolved,
                domain.len(),
                range.as_ref().map(Vec::len),
                budget,
            )?,
            other => return Err(FunctionError::UnsupportedType { kind: other }),
        };

        let faults = Faults::default();
        // Only a type 4 program can meet §7.10.5.3's three errors, so only its cell is watched.
        if matches!(kind, Kind::PostScript(_)) {
            watch::register(&faults.0);
        }
        let extent = Arc::new(Extent::of(&domain, range.as_deref(), &kind));
        Ok(Self {
            domain,
            range,
            kind,
            faults,
            extent,
        })
    }

    /// Whether the two are clones of one function that was built once.
    ///
    /// A function has no equality to ask for: a sampled one may hold 32 MiB. Every clone shares the
    /// one [`Extent`] made with it, and that allocation tells it from every other. `false` says
    /// nothing of what the two compute.
    #[must_use]
    pub fn is_a_clone_of(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.extent, &other.extent)
    }

    /// `1 − x`: the grey whose darkness is a tint, for a `Separation` space whose own tint
    /// transform cannot be used (ISO 32000-2 §8.6.6.4: 1.0 is "the darkest").
    pub(crate) fn darkness_of_a_tint() -> Self {
        let domain = vec![(0.0, 1.0)];
        let kind = Kind::Exponential {
            c0: vec![1.0],
            c1: vec![0.0],
            exponent: 1.0,
        };
        let extent = Arc::new(Extent::of(&domain, None, &kind));
        Self {
            domain,
            range: None,
            kind,
            faults: Faults::default(),
            extent,
        }
    }

    /// Builds the one-or-many form `/Function` takes in shadings.
    ///
    /// A shading may give a single function producing every colour component, or an array
    /// of single-output functions, one per component. Callers should not care which.
    ///
    /// # Errors
    ///
    /// See [`FunctionError`].
    pub fn parse_group(document: &Document, object: &Object) -> Result<Vec<Self>, FunctionError> {
        // One budget for the whole group rather than one per element: the array's own length
        // is somebody else's number, so a group of a million one-output functions would be
        // as unbounded as a stitching function naming a million.
        let mut budget = Budget::new();
        let resolved = document.resolve(object);
        match &resolved {
            Object::Array(items) => items
                .iter()
                .map(|item| Self::parse_within(document, item, &mut budget))
                .collect(),
            _ => Ok(vec![Self::parse_within(document, &resolved, &mut budget)?]),
        }
    }

    /// Where this function may be discontinuous, as values in its own input domain.
    ///
    /// §7.10.4's type 3 function "defines a stitching of the subdomains of several 1-input
    /// functions", and its `/Bounds` are exactly where one sub-function stops and the next
    /// begins — so a bound is the only place the standard lets a 1-input function jump. Two
    /// equal bounds make a subdomain of zero width, which is how a producer writes a *step*:
    /// `issue10572.pdf` does it twelve times to draw twenty-four hard stripes.
    ///
    /// A caller sampling this function into a table needs the list so that it can put a sample
    /// on each side of every jump; without it a step is averaged into a gradient as wide as
    /// the sampling interval. Types 0, 2 and 4 declare no discontinuity: a sampled function
    /// interpolates between its samples, an exponential one is smooth, and a PostScript
    /// program's branches are not declared anywhere a reader could find them.
    ///
    /// Nested stitching functions are followed, because the jump a sub-function contains is a
    /// jump of the whole: each is mapped back through `/Encode` and the subdomain it belongs
    /// to. Only the first input is considered — `/Bounds` applies to 1-input functions, which
    /// is all §7.10.4 defines.
    #[must_use]
    pub fn breakpoints(&self) -> Vec<f32> {
        // Recursion as deep as `MAX_STITCH_DEPTH`, over the `MAX_FUNCTIONS` a built tree may hold.
        fn walk(function: &Function, out: &mut Vec<f32>) {
            let Kind::Stitching {
                functions,
                bounds,
                encode,
            } = &function.kind
            else {
                return;
            };
            let (domain_low, domain_high) = function.domain.first().copied().unwrap_or((0.0, 1.0));
            out.extend(bounds.iter().copied());

            for (index, sub) in functions.iter().enumerate() {
                // The subdomain this sub-function covers, which is what `eval_stitching`
                // selects with.
                let low = if index == 0 {
                    domain_low
                } else {
                    bounds
                        .get(index.saturating_sub(1))
                        .copied()
                        .unwrap_or(domain_low)
                };
                let high = bounds.get(index).copied().unwrap_or(domain_high);
                let (encode_low, encode_high) = encode.get(index).copied().unwrap_or((0.0, 1.0));

                let mut inner = Vec::new();
                walk(sub, &mut inner);
                for at in inner {
                    // Undo the `/Encode` mapping, which is what `eval_stitching` applies on
                    // the way in. An encode range of zero width maps the whole subdomain to
                    // one point, so nothing inside it has a position of its own.
                    if (encode_high - encode_low).abs() <= f32::EPSILON {
                        continue;
                    }
                    let fraction = (at - encode_low) / (encode_high - encode_low);
                    out.push(low + fraction * (high - low));
                }
            }
        }

        let mut out = Vec::new();
        walk(self, &mut out);
        out.retain(|at| at.is_finite());
        out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        out.dedup();
        out
    }

    /// Evaluates the function, clipping inputs to the domain and outputs to the range.
    #[must_use]
    pub fn eval(&self, inputs: &[f32]) -> Vec<f32> {
        let mut outputs = Vec::new();
        let mut stack = Vec::new();
        self.eval_into(inputs, &mut outputs, &mut stack);
        outputs
    }

    /// [`Self::eval`] writing into buffers the caller owns, so that a grid of evaluations
    /// allocates once rather than once per cell.
    ///
    /// The answer is the same in every bit — this is the body [`Self::eval`] now calls — and
    /// what changes is where the memory comes from. §8.7.4.5.2's function of two variables is
    /// read at one cell per device pixel (ADR 0339), so a full-page type 1 shading asks for
    /// this a million times over, and an evaluation that allocated its own operand stack and
    /// its own result turned arithmetic into a million heap round trips. ADR 0364 has the
    /// measurement on the owner's `pi.pdf`.
    ///
    /// `stack` is a type 4 program's operand stack and is nothing to a function of any other
    /// type. It is the caller's for the same reason `outputs` is: it holds [`Value`]s rather
    /// than the `f32`s a caller wants back, so it can no longer *be* the output buffer, and a
    /// stack allocated here would be ADR 0364's million allocations again under another name.
    pub(crate) fn eval_into(&self, inputs: &[f32], outputs: &mut Vec<f32>, stack: &mut Vec<Value>) {
        // `pairs` refuses a `/Domain` longer than [`MAX_VALUES`], so the clipped inputs fit
        // in an array on the stack. The recursion below is bounded by [`MAX_STITCH_DEPTH`],
        // a height the built tree is held to, so at most nine of these are on the stack at once.
        let mut clipped = [0.0f32; MAX_VALUES];
        let count = self.domain.len().min(MAX_VALUES);
        for (index, (low, high)) in self.domain.iter().enumerate().take(MAX_VALUES) {
            let value = inputs.get(index).copied().unwrap_or(*low);
            if let Some(slot) = clipped.get_mut(index) {
                *slot = clamp(value, *low, *high);
            }
        }
        let clipped = clipped.get(..count).unwrap_or_default();

        outputs.clear();
        match &self.kind {
            Kind::Sampled(sampled) => sampled.eval_into(clipped, outputs),
            Kind::Exponential { c0, c1, exponent } => {
                let x = clipped.first().copied().unwrap_or(0.0);
                let factor = if (*exponent - 1.0).abs() < f32::EPSILON {
                    x
                } else {
                    x.powf(*exponent)
                };
                outputs.extend(
                    c0.iter()
                        .zip(c1.iter())
                        .map(|(start, end)| start + factor * (end - start)),
                );
            }
            Kind::Stitching {
                functions,
                bounds,
                encode,
            } => self.eval_stitching_into(functions, bounds, encode, clipped, outputs, stack),
            // §7.10.5.3: "The input variables shall constitute the initial operand stack; the
            // items remaining on the operand stack after execution of the function shall be the
            // output variables." The inputs arrive as real numbers — they are a `/Domain`'s
            // clipped coordinates — and what is left is read back as numbers. The same clause
            // makes a boolean left there, a count that differs from `/Range`'s and an overflow
            // errors; `parse_postscript` refuses each where it is proven on every path, and
            // what reaches here is a program whose error depends on its inputs. The cell still
            // gets an answer — a boolean read as 1 or 0, the count fixed by the range below —
            // and the fault is recorded for [`Self::evaluation_fault`], so the answer is not
            // passed off as the program's.
            // The `extend` is the cheapest form measured: a `reserve` and a `push` loop costs
            // 10 million instructions more on `function_based_shading.pdf` because the iterator
            // is `TrustedLen` and reserves once already (ADR 0371). The boolean test is a second
            // pass over the handful of outputs, taken only to set a bit.
            Kind::PostScript(program) => {
                stack.clear();
                stack.extend(clipped.iter().map(|input| Value::Real(*input)));
                if evaluate_postscript(program, stack) {
                    self.faults.record(EvaluationFault::StackOverflow);
                }
                outputs.extend(stack.iter().map(|value| value.number()));
                if stack.iter().any(|value| matches!(value, Value::Boolean(_))) {
                    self.faults.record(EvaluationFault::NonNumberOutput);
                }
                if self
                    .range
                    .as_ref()
                    .is_some_and(|range| range.len() != outputs.len())
                {
                    self.faults.record(EvaluationFault::OutputCount);
                }
            }
        }

        if let Some(range) = &self.range {
            outputs.truncate(range.len());
            // A function that produced another count still has to answer with the number its
            // range promises, or the caller reads a colour component that is not there; for a
            // type 4 program that is §7.10.5.3's error, recorded above as a fault.
            while outputs.len() < range.len() {
                outputs.push(0.0);
            }
            for (value, (low, high)) in outputs.iter_mut().zip(range.iter()) {
                *value = clamp(*value, *low, *high);
            }
        }
    }

    /// The first §7.10.5.3 error an evaluation of this function, or of a function it stitches,
    /// has met — `None` while every evaluation has been one the clause allows.
    ///
    /// A caller that samples a function and has a report asks this afterwards; the values it was
    /// given are the evaluator's stand-ins for the ones the program failed to produce
    /// ([`EvaluationFault`] says which).
    #[must_use]
    pub fn evaluation_fault(&self) -> Option<EvaluationFault> {
        // A walk rather than a stored measure, because a fault is met after the function is built.
        // Recursion as deep as `MAX_STITCH_DEPTH`, over the `MAX_FUNCTIONS` a built tree may hold.
        self.faults.first().or_else(|| match &self.kind {
            Kind::Stitching { functions, .. } => functions.iter().find_map(Self::evaluation_fault),
            Kind::Sampled(_) | Kind::Exponential { .. } | Kind::PostScript(_) => None,
        })
    }

    /// How many values this function returns, when that is known before evaluating.
    #[must_use]
    pub fn outputs(&self) -> Option<usize> {
        match (&self.range, &self.kind) {
            (Some(range), _) => Some(range.len()),
            (None, Kind::Exponential { c0, .. }) => Some(c0.len()),
            (None, Kind::Stitching { functions, .. }) => functions.first().and_then(Self::outputs),
            _ => None,
        }
    }

    /// Whether some input could make this function, or a function it stitches, meet one of
    /// §7.10.5.3's run-time errors — a count of outputs other than `/Range`'s, an output that is
    /// not a number, an overflow of the operand stack — as far as a walk of its program can tell.
    ///
    /// `false` is a proof over every path through every type 4 program it holds
    /// (`faults_excluded`); `true` is "a run may", or "the walk could not decide", which a type 4
    /// function with no `/Range` always is, having no count to hold its outputs to. Types 0, 2
    /// and 3 have no such error to meet.
    #[must_use]
    pub fn may_fault(&self) -> bool {
        *self.extent.may_fault.get_or_init(|| match &self.kind {
            Kind::PostScript(program) => self
                .range
                .as_ref()
                .is_none_or(|range| !faults_excluded(program, self.domain.len(), range.len())),
            // Each member answers from its own `Extent` once it has been asked.
            Kind::Stitching { functions, .. } => functions.iter().any(Self::may_fault),
            Kind::Sampled(_) | Kind::Exponential { .. } => false,
        })
    }

    /// This function as the flat program a device evaluates, when it is one a device may
    /// stand in for over `region`.
    ///
    /// **The whole point of the conditions is that both readings answer the same question.**
    /// A device handed this list evaluates it at a point and clips the result to the `Range`
    /// the caller states beside it; `Self::eval_into` does two more things first, and each
    /// is a condition here rather than something the device is trusted to reproduce:
    ///
    /// - **§7.10.1 clips the inputs to the `/Domain`** — "\[i]nput values passed to the
    ///   function shall be clipped to the domain" — and a device evaluating a §8.7.4.5.2 type
    ///   1 shading is handed the *shading's* domain rectangle, which §8.7.4.5.2 makes a
    ///   *region* rather than a clamp. Where this function's own `/Domain` contains that
    ///   rectangle the clip is the identity over every point the device will ask about, and
    ///   the two agree; where it does not, one path would fold a strip of the rectangle onto
    ///   its edge and the other would not, so there is no program to hand over.
    /// - **`/Range` is required for a type 4 function** (§7.10.5.3) and this returns nothing
    ///   without one, because the caller has to state it and a device clipping to a range
    ///   nobody declared would be a bound this project invented.
    /// - **No input may reach one of §7.10.5.3's run-time errors** ([`Self::may_fault`]). The
    ///   processor's evaluator records each one it meets on the function ([`EvaluationFault`]),
    ///   and a page's report says so; a device evaluating the program per pixel records nothing.
    ///   A program the walk cannot clear is drawn from the processor's grid, whose every cell is
    ///   asked, so a fault is said wherever it can occur (ADR 2940).
    ///
    /// `region` is `[x_min, x_max, y_min, y_max]`, Table 78's own order.
    #[must_use]
    pub fn device_program(&self, region: [f32; 4]) -> Option<Arc<[ProgramStep]>> {
        let Kind::PostScript(program) = &self.kind else {
            return None;
        };
        self.range.as_ref()?;
        // Two inputs, both clipped, and the clip has to be a no-op over the whole rectangle.
        let [(x_low, x_high), (y_low, y_high)] =
            <[(f32, f32); 2]>::try_from(self.domain.as_slice()).ok()?;
        let [left, right, bottom, top] = region;
        if x_low > left.min(right)
            || x_high < left.max(right)
            || y_low > bottom.min(top)
            || y_high < bottom.max(top)
        {
            return None;
        }
        if self.may_fault() {
            return None;
        }
        program
            .iter()
            .map(device_step)
            .collect::<Option<Vec<_>>>()
            .map(Arc::from)
    }

    /// §7.10.1's `/Range`, as `[min, max]` per output component — `None` where the function
    /// declares none, which every type but 0 and 4 is allowed to do.
    #[must_use]
    pub fn range_bounds(&self) -> Option<&[(f32, f32)]> {
        self.range.as_deref()
    }

    /// How many numbers this function holds — its samples and their spline coefficients, its
    /// coefficients, its bounds, its instructions, its sub-functions' — which is what keeping it
    /// costs.
    ///
    /// A count of numbers rather than of bytes because each is one `f32`, one pair member or one
    /// instruction, so a bound written in them says what it bounds without an argument about
    /// layout. `crate::shading`'s memo of parsed functions is held to one.
    pub(crate) fn held_values(&self) -> usize {
        self.extent.held_values
    }

    /// An upper bound on the steps one evaluation of this function takes, in the unit of one
    /// arithmetic operation on one value.
    ///
    /// What a function-based shading prices each cell of its lattice at, so that a lattice of a
    /// costly function is coarsened before it is evaluated rather than evaluated for hours
    /// (review 2495's L04, ADR 5688). Each term is the evaluator's own worst case:
    ///
    /// - **type 0**: 2^k corners of k + n steps each, k the inputs with a `/Size` of two or more
    ///   ([`MAX_INTERPOLATED_INPUTS`]); 4^m terms under `/Order 3`'s spline;
    /// - **type 2**: one step a component;
    /// - **type 3**: the search through `/Bounds` and the costliest subfunction, since one
    ///   evaluation runs exactly one;
    /// - **type 4**: one step an instruction, since every jump runs forward and so no
    ///   instruction runs twice — except `copy` and `roll`, which move up to the whole stack and
    ///   are priced at the deepest the stack can be where they stand ([`postscript_cost`]).
    ///
    /// Clipping to `/Domain` and `/Range` adds one step a value.
    pub(crate) fn evaluation_cost(&self) -> u64 {
        *self
            .extent
            .evaluation_cost
            .get_or_init(|| self.priced_evaluation())
    }

    /// [`Self::evaluation_cost`], computed.
    fn priced_evaluation(&self) -> u64 {
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let own = match &self.kind {
            Kind::Sampled(sampled) => {
                let outputs = count(sampled.outputs);
                let (terms, inputs) = match &sampled.interpolation {
                    Interpolation::Multilinear => {
                        let k = sampled.size.iter().filter(|n| **n >= 2).count();
                        (
                            1u64.checked_shl(u32::try_from(k).unwrap_or(u32::MAX)),
                            count(k),
                        )
                    }
                    Interpolation::CubicSpline(_) => {
                        let m = sampled.size.len();
                        (
                            4u64.checked_pow(u32::try_from(m).unwrap_or(u32::MAX)),
                            count(m),
                        )
                    }
                };
                terms
                    .unwrap_or(u64::MAX)
                    .saturating_mul(inputs.saturating_add(outputs))
                    .saturating_add(count(sampled.size.len()))
            }
            Kind::Exponential { c0, .. } => count(c0.len()),
            // Each member answers from its own `Extent` once it has been asked.
            Kind::Stitching {
                functions, bounds, ..
            } => functions
                .iter()
                .map(Self::evaluation_cost)
                .max()
                .unwrap_or(0)
                .saturating_add(count(bounds.len())),
            Kind::PostScript(program) => postscript_cost(program, self.domain.len()),
        };
        own.saturating_add(count(self.domain.len()))
            .saturating_add(self.range.as_ref().map_or(0, |range| count(range.len())))
    }

    /// Selects the sub-function covering an input and re-maps the input onto its domain.
    ///
    /// The sub-function writes into the same buffer, so a chain of stitched functions costs
    /// one allocation for the whole chain rather than one per link.
    fn eval_stitching_into(
        &self,
        functions: &[Function],
        bounds: &[f32],
        encode: &[(f32, f32)],
        clipped: &[f32],
        outputs: &mut Vec<f32>,
        stack: &mut Vec<Value>,
    ) {
        let x = clipped.first().copied().unwrap_or(0.0);
        let (domain_low, domain_high) = self.domain.first().copied().unwrap_or((0.0, 1.0));

        // The sub-domain containing x: the first bound above it, or the last function. ISO
        // 32000-2 §7.10.4 makes the first interval [Domain0, Bounds0] closed where the two are
        // equal, and then:
        //
        // > For the degenerate case, if the first bound, Bounds 0 , is equal to Domain 0 then x′
        // > shall be defined to be Encode 0 .
        //
        // so x at that bound (the clipped input never lies below it) is the first function's,
        // whose zero-width interval `interpolate` maps to Encode 0.
        //
        // "Equal" is numeric equality, under which −0 and +0 are one number, so the comparison
        // is IEEE 754's `==` rather than `total_cmp`, which orders −0 below +0.
        #[expect(
            clippy::float_cmp,
            reason = "§7.10.4's degenerate case is exact numeric equality, with no tolerance"
        )]
        let first_is_degenerate = bounds.first().is_some_and(|first| *first == domain_low);
        let index = if first_is_degenerate && x <= domain_low {
            0
        } else {
            bounds
                .iter()
                .position(|bound| x < *bound)
                .unwrap_or(bounds.len())
        };
        let low = if index == 0 {
            domain_low
        } else {
            bounds
                .get(index.saturating_sub(1))
                .copied()
                .unwrap_or(domain_low)
        };
        let high = bounds.get(index).copied().unwrap_or(domain_high);

        let (encode_low, encode_high) = encode.get(index).copied().unwrap_or((0.0, 1.0));
        let mapped = interpolate(x, low, high, encode_low, encode_high);

        // No sub-function at that index leaves the buffer as the caller cleared it, which is
        // the empty answer the allocating form returned.
        if let Some(function) = functions.get(index) {
            function.eval_into(&[mapped], outputs, stack);
        }
    }

    fn parse_exponential(document: &Document, dict: &Dictionary) -> Result<Kind, FunctionError> {
        let c0 = numbers(document, dict, "C0", MAX_VALUES).unwrap_or_else(|| vec![0.0]);
        let c1 = numbers(document, dict, "C1", MAX_VALUES).unwrap_or_else(|| vec![1.0]);
        if c0.len() != c1.len() || c0.is_empty() || c0.len() > MAX_VALUES {
            return Err(FunctionError::Malformed {
                detail: format!("/C0 has {} values and /C1 has {}", c0.len(), c1.len()),
            });
        }
        // ISO 32000-2 §7.10.3, Table 40: `/N` is "( Required ) The interpolation exponent", and
        // unlike `/C0` and `/C1` beside it the table states no default — so a function without
        // one, or with one that is no number, defines no curve, and it is refused by name as a
        // missing `/Domain` is rather than drawn under an exponent the file never stated.
        let exponent = document
            .get_key(dict, "N")
            .as_number()
            .map(narrow)
            .ok_or_else(|| FunctionError::Malformed {
                detail: "a type 2 function needs the number /N, which Table 40 requires".to_owned(),
            })?;
        Ok(Kind::Exponential { c0, c1, exponent })
    }

    fn parse_stitching(
        document: &Document,
        dict: &Dictionary,
        domain: &[(f32, f32)],
        budget: &mut Budget,
    ) -> Result<Kind, FunctionError> {
        if budget.depth >= MAX_STITCH_DEPTH {
            return Err(nested_too_deep());
        }
        let array = document.get_key(dict, "Functions");
        let items = array.as_array().ok_or_else(|| FunctionError::Malformed {
            detail: "no /Functions".to_owned(),
        })?;
        // Refused before any member is built, and a cut all the same: the bound is the tree's,
        // and the members it names are what the tree asks of it (review 2495's L08, ADR 5958).
        if items.len() > budget.remaining() {
            let used = MAX_FUNCTIONS.saturating_sub(budget.remaining());
            // not a repair: counts of this reader's own bound, which saturate rather than wrap.
            let cut = Cut {
                bound: &FUNCTION_TREE_FUNCTIONS,
                at: Site::WholeFile,
                spent: u64::try_from(used.saturating_add(items.len())).unwrap_or(u64::MAX),
                limit: u64::try_from(MAX_FUNCTIONS).unwrap_or(u64::MAX),
            };
            document.record_cut(cut);
            return Err(FunctionError::from(cut));
        }
        budget.depth = budget.depth.saturating_add(1);
        let functions = items
            .iter()
            .map(|item| Self::parse_within(document, item, budget))
            .collect::<Result<Vec<_>, _>>();
        budget.depth = budget.depth.saturating_sub(1);
        let functions = functions?;

        // §7.10.4's `/Bounds` holds k − 1 numbers and its `/Encode` 2 × k, so both scale with
        // the number of subfunctions rather than with a component count — which is why
        // [`MAX_FUNCTIONS`] is what bounds them here and [`MAX_VALUES`] bounds `/Domain`.
        let bounds = numbers(document, dict, "Bounds", MAX_FUNCTIONS).unwrap_or_default();
        let encode = pairs(document, dict, "Encode", MAX_FUNCTIONS).unwrap_or_else(|| {
            // The specification requires /Encode, but a missing one is far better treated
            // as the identity than as a reason to drop the whole shading.
            vec![(0.0, 1.0); functions.len()]
        });

        if bounds.len().saturating_add(1) != functions.len() {
            return Err(FunctionError::Malformed {
                detail: format!(
                    "{} functions need {} bounds, found {}",
                    functions.len(),
                    functions.len().saturating_sub(1),
                    bounds.len()
                ),
            });
        }
        // Bounds must ascend and lie inside the domain, or the search below picks
        // sub-functions that were never meant to apply.
        let (low, high) = domain.first().copied().unwrap_or((0.0, 1.0));
        if bounds.windows(2).any(|pair| pair[0] > pair[1])
            || bounds.iter().any(|bound| *bound < low || *bound > high)
        {
            return Err(FunctionError::Malformed {
                detail: "/Bounds are not ascending within /Domain".to_owned(),
            });
        }

        Ok(Kind::Stitching {
            functions: functions.into(),
            bounds,
            encode,
        })
    }

    fn parse_sampled(
        document: &Document,
        object: &Object,
        dict: &Dictionary,
        domain: &[(f32, f32)],
        range: Option<&[(f32, f32)]>,
        budget: &mut Budget,
    ) -> Result<Sampled, FunctionError> {
        /// Bounds the sample grid, so a hostile `/Size` cannot ask for a huge allocation.
        const MAX_SAMPLES: usize = 1 << 22;

        let range = range.ok_or_else(|| FunctionError::Malformed {
            detail: "a sampled function needs /Range".to_owned(),
        })?;
        let stream = object.as_stream().ok_or_else(|| FunctionError::Malformed {
            detail: "a sampled function must be a stream".to_owned(),
        })?;

        let size: Vec<usize> = numbers(document, dict, "Size", MAX_VALUES)
            .ok_or_else(|| FunctionError::Malformed {
                detail: "no /Size".to_owned(),
            })?
            .iter()
            .map(|value| {
                // A grid size is a count; anything fractional or negative is malformed
                // and is caught by the zero check below.
                if value.is_finite() && *value >= 0.0 && *value < 1e9 {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "guarded finite, non-negative and below a billion"
                    )]
                    {
                        *value as usize
                    }
                } else {
                    0
                }
            })
            .collect();
        if size.len() != domain.len() || size.contains(&0) {
            return Err(FunctionError::Malformed {
                detail: "/Size does not match /Domain".to_owned(),
            });
        }
        interpolates_within_bound(&size)?;

        let bits = document.integer_key(dict, "BitsPerSample").unwrap_or(8);
        if !matches!(bits, 1 | 2 | 4 | 8 | 12 | 16 | 24 | 32) {
            return Err(FunctionError::Malformed {
                detail: format!("/BitsPerSample is {bits}"),
            });
        }
        let bits = u32::try_from(bits).unwrap_or(8);

        let outputs = range.len();
        let total = size
            .iter()
            .try_fold(outputs, |acc, n| acc.checked_mul(*n))
            .ok_or_else(|| FunctionError::Malformed {
                detail: "/Size overflows".to_owned(),
            })?;
        if total > MAX_SAMPLES {
            return Err(FunctionError::Malformed {
                detail: format!("{total} samples exceeds the limit"),
            });
        }

        // `/Decode` maps raw sample values onto output values; its default is `/Range`.
        let decode = pairs(document, dict, "Decode", MAX_VALUES).unwrap_or_else(|| range.to_vec());
        let max = if bits >= 32 {
            f64::from(u32::MAX)
        } else {
            f64::from((1u32 << bits).saturating_sub(1))
        };

        // Charged before the table is reserved, and the stream decoded only as far as the table
        // reaches: bytes past it are the file's (§7.10.2 sets a floor and no ceiling) and nothing
        // here reads them (review 2495's L02 and L03, ADRs 5686 and 5687).
        budget.hold(document, total)?;
        let need = sample_bytes(total, bits)?;
        let data = document
            .decoded_prefix(stream, need)
            .map_err(|_| FunctionError::Malformed {
                detail: "sample data did not decode".to_owned(),
            })?
            .data;
        holds_the_sample_array(&data, total, bits)?;

        let mut samples = Vec::with_capacity(total);
        let mut reader = BitReader::new(&data);
        for index in 0..total {
            let raw = reader.read(bits).unwrap_or(0);
            let component = index.checked_rem(outputs).unwrap_or(0);
            let (low, high) = decode.get(component).copied().unwrap_or((0.0, 1.0));
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a sample is at most 32 bits, well inside f32's exact range after \
                          the division below"
            )]
            let normalised = (f64::from(raw) / max) as f32;
            samples.push(low + normalised * (high - low));
        }

        let encode = pairs(document, dict, "Encode", MAX_VALUES)
            .unwrap_or_else(|| size.iter().map(|n| (0.0, last_index(*n))).collect());

        Ok(Sampled {
            interpolation: Self::interpolation(document, dict, &size, outputs, &samples, budget)?,
            size,
            outputs,
            samples,
            domain: domain.to_vec(),
            encode,
        })
    }

    /// Table 39's `/Order`, read and prepared.
    ///
    /// ISO 32000-2 §7.10.2, Table 39:
    ///
    /// > Valid values shall be 1 and 3, specifying linear and cubic spline interpolation,
    /// > respectively. Default value: 1 .
    ///
    /// and, below the table:
    ///
    /// > If Size is less than 4, cubic spline interpolation is not possible and Order 3 shall be
    /// > ignored if specified.
    ///
    /// The entry is one order for the whole function, so a `/Size` with any dimension below four
    /// ignores it for every dimension: a function interpolated by a spline along one input and
    /// linearly along another is an order the table does not list. A value the table does not list
    /// is refused, as an unlisted `/BitsPerSample` is, because interpolating it linearly would
    /// substitute an order for the one the producer stated (trap 5); no corpus function states one
    /// (ADR 1636).
    ///
    /// The spline's coefficient table is the sample table widened by two in every dimension, and
    /// is held to the sample table's own budget for the same reason.
    fn interpolation(
        document: &Document,
        dict: &Dictionary,
        size: &[usize],
        outputs: usize,
        samples: &[f32],
        budget: &mut Budget,
    ) -> Result<Interpolation, FunctionError> {
        /// The most coefficients a spline may hold, [`Self::parse_sampled`]'s sample bound.
        const MAX_COEFFICIENTS: usize = 1 << 22;

        let order = match document.get_key(dict, "Order") {
            Object::Null => 1,
            stated => document.integer(&stated, Site::WholeFile).ok_or_else(|| {
                FunctionError::Malformed {
                    detail: format!("/Order is a {}", stated.type_name()),
                }
            })?,
        };
        match order {
            1 => Ok(Interpolation::Multilinear),
            3 if size.iter().any(|n| *n < 4) => Ok(Interpolation::Multilinear),
            3 => {
                let count = cubic_spline::coefficient_count(size, outputs)
                    .filter(|count| *count <= MAX_COEFFICIENTS)
                    .ok_or_else(|| FunctionError::Malformed {
                        detail: "the /Order 3 coefficient table exceeds the limit".to_owned(),
                    })?;
                budget.hold(document, count)?;
                let coefficients = cubic_spline::coefficients(samples, size, outputs);
                debug_assert_eq!(coefficients.len(), count);
                Ok(Interpolation::CubicSpline(coefficients))
            }
            other => Err(FunctionError::Malformed {
                detail: format!("/Order is {other}"),
            }),
        }
    }

    fn parse_postscript(
        document: &Document,
        object: &Object,
        inputs: usize,
        outputs: Option<usize>,
        budget: &mut Budget,
    ) -> Result<Kind, FunctionError> {
        let stream = object.as_stream().ok_or_else(|| FunctionError::Malformed {
            detail: "a PostScript function must be a stream".to_owned(),
        })?;
        // A prefix of a program is a different program, so past the bound the stream is refused
        // rather than cut (review 2495's L03, ADR 5687).
        // Past the bound it is this reader's cut, named as the function tree's bounds are; a
        // chain that will not decode at all is the file's, and stays malformed (ADR 6010).
        let data = match document.decoded_within(stream, MAX_PROGRAM_BYTES) {
            Ok(decoded) if decoded.data.len() <= MAX_PROGRAM_BYTES => decoded.data,
            Ok(decoded) => return Err(program_bytes_cut(document, decoded.data.len())),
            Err(pdf_syntax::StreamRefusal::Filter {
                why: pdf_syntax::filter::FilterRefusal::TooLarge { .. },
                ..
            }) => {
                return Err(program_bytes_cut(
                    document,
                    MAX_PROGRAM_BYTES.saturating_add(1),
                ));
            }
            Err(_) => {
                return Err(FunctionError::Malformed {
                    detail: format!("the program did not decode within {MAX_PROGRAM_BYTES} bytes"),
                });
            }
        };
        let program = compile_postscript(&data).inspect_err(|error| {
            // The compiler holds no document, so the cut its bound made is recorded here, where
            // one is (review 2495's L05, ADR 6010).
            if error.bound() == Some(FUNCTION_PROGRAM_INSTRUCTIONS.name) {
                document.record_cut(instructions_cut());
            }
        })?;
        budget.hold(document, program.len())?;
        // Before the fold rather than after it, and the order is load-bearing: `true 0 gt` is a
        // closed island, so folding replaces the whole departure with the one value this reading
        // says it does not have. [`provable_error`] has the clauses and the argument.
        if let Some(error) = provable_error(&program, inputs, outputs) {
            return Err(FunctionError::Malformed {
                detail: error.detail().to_owned(),
            });
        }
        // §7.10.5.3 makes the inputs "the initial operand stack", so the walk starts where the
        // evaluator does — which is what lets it model the depth at all.
        let folded = fold_constants(&program, inputs).unwrap_or(program);
        Ok(Kind::PostScript(folded.into()))
    }
}

/// Whether a Type 0 function's stream is long enough for the array it describes.
///
/// ISO 32000-2 §7.10.2:
///
/// > The stream data shall be long enough to contain the entire sample array, as indicated by
/// > Size , Range , and BitsPerSample ; see 7.3.8.2, "Stream extent".
///
/// Without it the bit reader answers 0 for every sample the stream does not hold — a value nobody
/// wrote, mapped through `/Decode` and interpolated into the samples beside it, so a tint
/// transform or a shading is evaluated over a function the file never carried. That is the
/// substitutive half of trap 5's test: a short sample table does not draw part of a gradient, it
/// draws a different one. So the function is refused and its caller reports it, where §7.8.2's
/// content stream keeps its prefix (ADR 0343) because a prefix of *that* is a shorter sequence of
/// the same kind.
///
/// `total` is Size × Range's pairs, which is the sample count the clause names.
///
/// # Errors
///
/// [`FunctionError::Malformed`], naming both numbers.
fn holds_the_sample_array(data: &[u8], total: usize, bits: u32) -> Result<(), FunctionError> {
    let need = sample_bytes(total, bits)?;
    if data.len() < need {
        return Err(FunctionError::Malformed {
            detail: format!(
                "the sample array needs {need} bytes and the stream holds {}",
                data.len()
            ),
        });
    }
    Ok(())
}

/// Refuses a type 0 function that interpolates along more than [`MAX_INTERPOLATED_INPUTS`]
/// inputs, whose 2^k corners an evaluation would walk (review 2495's L01, ADR 5685).
///
/// # Errors
///
/// [`FunctionError::Malformed`], naming the count.
fn interpolates_within_bound(size: &[usize]) -> Result<(), FunctionError> {
    let interpolated = size.iter().filter(|count| **count >= 2).count();
    if interpolated > MAX_INTERPOLATED_INPUTS {
        return Err(FunctionError::Malformed {
            detail: format!(
                "{interpolated} inputs interpolated, past the limit of {MAX_INTERPOLATED_INPUTS}"
            ),
        });
    }
    Ok(())
}

/// An upper bound on the steps one run of a type 4 program takes, for
/// [`Function::evaluation_cost`].
///
/// Every jump the compiler writes runs forward, so each instruction runs at most once and one
/// step each would be the whole price, but for the two operators whose work is the stack's
/// depth: `copy` duplicates up to the whole stack and `roll` rotates it. Each is priced at the
/// deepest the stack can be where it stands, a bound kept in program order — the inputs, plus
/// one for every instruction before it (none pushes more than one value, `copy` aside), and
/// `copy` doubling it — and never more than [`MAX_STACK`], the evaluator's own ceiling. A
/// program that builds a deep stack to roll it is priced at what it moves; an ordinary one,
/// whose stack is a few values deep, at little more than its length.
fn postscript_cost(program: &[Instruction], inputs: usize) -> u64 {
    let mut deepest = inputs.min(MAX_STACK);
    let mut cost = 0u64;
    for instruction in program {
        let step = match instruction {
            Instruction::Operator(Operator::Copy) => {
                let moved = deepest;
                deepest = deepest.saturating_mul(2).min(MAX_STACK);
                moved
            }
            Instruction::Operator(Operator::Roll) => deepest,
            _ => {
                deepest = deepest.saturating_add(1).min(MAX_STACK);
                1
            }
        };
        cost = cost.saturating_add(u64::try_from(step.max(1)).unwrap_or(u64::MAX));
    }
    cost
}

/// The bytes `total` samples of `bits` bits each fill: §7.10.2's sample array, which is what a
/// type 0 function's stream must hold and all of it that is read.
///
/// # Errors
///
/// [`FunctionError::Malformed`] where the count overflows.
fn sample_bytes(total: usize, bits: u32) -> Result<usize, FunctionError> {
    total
        .checked_mul(bits as usize)
        .map(|width| width.div_ceil(8))
        .ok_or_else(|| FunctionError::Malformed {
            detail: "the sample array overflows".to_owned(),
        })
}

impl Sampled {
    /// Evaluates between the surrounding grid samples, by the interpolation `/Order` chose.
    ///
    /// ISO 32000-2 §7.10.2 encodes each clipped input from the function's own domain:
    ///
    /// > ei = Interpolate (x i ′ , Domain2i , Domain 2i+1 , Encode 2i , Encode 2i+1 )
    ///
    /// and clips the result to the table, `e′ = min(max(e, 0), Size − 1)`.
    ///
    /// Writes into the caller's buffer for [`Function::eval_into`]'s reason: this is called
    /// once per cell of a device-resolution grid, and the three vectors it used to allocate
    /// were three allocations per cell.
    fn eval_into(&self, inputs: &[f32], out: &mut Vec<f32>) {
        // The grid position each input falls at, split into the sample below it and the
        // fraction beyond that sample. `numbers` refuses a `/Size` longer than
        // [`MAX_VALUES`], so both fit in arrays on the stack.
        let mut base = [0usize; MAX_VALUES];
        let mut fraction = [0.0f32; MAX_VALUES];
        for (index, count) in self.size.iter().enumerate().take(MAX_VALUES) {
            let x = inputs.get(index).copied().unwrap_or(0.0);
            let (domain_low, domain_high) = self.domain.get(index).copied().unwrap_or((0.0, 1.0));
            let (low, high) = self.encode.get(index).copied().unwrap_or((0.0, 1.0));
            #[expect(
                clippy::cast_precision_loss,
                reason = "grid sizes are bounded by MAX_SAMPLES"
            )]
            let last = count.saturating_sub(1) as f32;
            let position = clamp(
                interpolate(x, domain_low, domain_high, low, high),
                0.0,
                last,
            );
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "position is clamped to 0..=last, so the floor is a valid index"
            )]
            let floor = position.floor() as usize;
            if let Some(slot) = base.get_mut(index) {
                *slot = floor.min(count.saturating_sub(1));
            }
            if let Some(slot) = fraction.get_mut(index) {
                *slot = position - position.floor();
            }
        }

        out.clear();
        out.resize(self.outputs, 0.0f32);

        if let Interpolation::CubicSpline(coefficients) = &self.interpolation {
            self.eval_spline(coefficients, &base, &fraction, out);
            return;
        }

        // Interpolate over the corners of the cell the inputs fall in, along only the inputs
        // that sit between two samples. An input of `/Size` 1, or one exactly on a sample, has a
        // fraction of zero: its upper corner weighs nothing, so walking it would double the work
        // for terms that add zero. That leaves at most [`MAX_INTERPOLATED_INPUTS`] inputs, which
        // `parse_sampled` holds every function to, so at most 2^16 corners — where walking every
        // input walked 2^m for an m Table 39 does not bound (review 2495's L01, ADR 5685). The
        // corners that remain are visited in the order the whole walk visited them, and each
        // weight is the same product less its factors of one, so the sum is the same bits.
        let mut walked = [0usize; MAX_INTERPOLATED_INPUTS];
        let mut strides = [0usize; MAX_VALUES];
        let mut walking = 0usize;
        let mut origin = 0usize;
        let mut stride = 1usize;
        for (dimension, count) in self.size.iter().enumerate().take(MAX_VALUES) {
            if let Some(slot) = strides.get_mut(dimension) {
                *slot = stride;
            }
            origin = origin.saturating_add(
                base.get(dimension)
                    .copied()
                    .unwrap_or(0)
                    .saturating_mul(stride),
            );
            stride = stride.saturating_mul(*count);
            if *count >= 2
                && fraction.get(dimension).copied().unwrap_or(0.0) != 0.0
                && let Some(slot) = walked.get_mut(walking)
            {
                *slot = dimension;
                walking = walking.saturating_add(1);
            }
        }
        let walked = walked.get(..walking).unwrap_or_default();

        // `walking` is at most sixteen, so the shift cannot overflow.
        for corner in 0..1usize
            .checked_shl(u32::try_from(walking).unwrap_or(0))
            .unwrap_or(0)
        {
            let mut weight = 1.0f32;
            let mut offset = origin;
            for (bit, dimension) in walked.iter().enumerate() {
                let up = corner
                    .checked_shr(u32::try_from(bit).unwrap_or(0))
                    .unwrap_or(0)
                    & 1;
                let f = fraction.get(*dimension).copied().unwrap_or(0.0);
                if up == 1 {
                    weight *= f;
                    // A non-zero fraction puts the sample below the last, so the one above it
                    // is in the table.
                    offset = offset.saturating_add(strides.get(*dimension).copied().unwrap_or(0));
                } else {
                    weight *= 1.0 - f;
                }
            }
            if weight == 0.0 {
                continue;
            }
            for (component, value) in out.iter_mut().enumerate() {
                let at = offset
                    .saturating_mul(self.outputs)
                    .saturating_add(component);
                *value += weight * self.samples.get(at).copied().unwrap_or(0.0);
            }
        }
    }
}

impl Sampled {
    /// The not-a-knot spline's value at the grid position `base + fraction` (ADR 1636).
    ///
    /// Each input reads the four coefficients around its cell, so a function of m inputs sums
    /// 4^m terms where the multilinear path sums 2^m. A position on the last sample is taken as
    /// the far end of the last cell rather than the start of a cell beyond the table, which is
    /// where the four weights still reach only coefficients the table holds.
    fn eval_spline(
        &self,
        coefficients: &[f32],
        base: &[usize; MAX_VALUES],
        fraction: &[f32; MAX_VALUES],
        out: &mut [f32],
    ) {
        let dimensions = self.size.len().min(MAX_VALUES);
        let mut cell = [0usize; MAX_VALUES];
        let mut weights = [[0.0f32; 4]; MAX_VALUES];
        for (dimension, count) in self.size.iter().enumerate().take(MAX_VALUES) {
            let floor = base.get(dimension).copied().unwrap_or(0);
            let t = fraction.get(dimension).copied().unwrap_or(0.0);
            // `interpolation` admits a spline only where every count is at least four.
            let last_cell = count.saturating_sub(2);
            let (at, t) = if floor > last_cell {
                (last_cell, t + 1.0)
            } else {
                (floor, t)
            };
            if let Some(slot) = cell.get_mut(dimension) {
                *slot = at;
            }
            if let Some(slot) = weights.get_mut(dimension) {
                *slot = cubic_spline::weights(t);
            }
        }

        let terms = 4usize
            .checked_pow(u32::try_from(dimensions).unwrap_or(u32::MAX))
            .unwrap_or(0);
        for term in 0..terms {
            let mut weight = 1.0f32;
            let mut offset = 0usize;
            let mut stride = 1usize;
            let mut digits = term;
            for (dimension, count) in self.size.iter().enumerate().take(dimensions) {
                let step = digits.checked_rem(4).unwrap_or(0);
                digits = digits.checked_div(4).unwrap_or(0);
                weight *= weights
                    .get(dimension)
                    .and_then(|four| four.get(step))
                    .copied()
                    .unwrap_or(0.0);
                let index = cell
                    .get(dimension)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(step);
                offset = offset.saturating_add(index.saturating_mul(stride));
                stride = stride.saturating_mul(count.saturating_add(2));
            }
            if weight == 0.0 {
                continue;
            }
            for (component, value) in out.iter_mut().enumerate() {
                let at = offset
                    .saturating_mul(self.outputs)
                    .saturating_add(component);
                *value += weight * coefficients.get(at).copied().unwrap_or(0.0);
            }
        }
    }
}

/// Reads big-endian bit fields of arbitrary width from a byte slice.
pub(crate) struct BitReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl<'a> BitReader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, bit: 0 }
    }

    /// How many bits have been consumed.
    pub(crate) fn position(&self) -> usize {
        self.bit
    }

    /// How many bits are left to read.
    pub(crate) fn remaining(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit)
    }

    /// Reads the next `bits` bits, or `None` past the end of the data.
    ///
    /// A read that starts on a byte and takes whole bytes is those bytes, the most significant
    /// first, and is taken as bytes. §7.10.2's samples and §8.7.4.5.5's mesh data are nearly
    /// always 8, 16 or 32 bits wide, and the bit at a time below cost a sampled function's parse
    /// about two hundred instructions a sample — 41 functions a turn of `bug1721218_reduced.pdf`,
    /// each of four thousand samples (ADR 2332). Any other read, and an aligned one that would run
    /// past the end, takes the bit at a time, so where a read stops short is unchanged.
    pub(crate) fn read(&mut self, bits: u32) -> Option<u32> {
        if bits <= 32 && bits.is_multiple_of(8) && self.bit.is_multiple_of(8) {
            let start = self.bit / 8;
            let end = start.checked_add(usize::try_from(bits / 8).ok()?)?;
            if let Some(bytes) = self.data.get(start..end) {
                self.bit = end.checked_mul(8)?;
                return Some(
                    bytes
                        .iter()
                        .fold(0, |value, byte| (value << 8) | u32::from(*byte)),
                );
            }
        }
        self.read_bit_by_bit(bits)
    }

    /// [`Self::read`] one bit at a time: any width, from any bit.
    fn read_bit_by_bit(&mut self, bits: u32) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..bits {
            let byte = self.data.get(self.bit.checked_div(8)?)?;
            let shift = 7u32.checked_sub(u32::try_from(self.bit.checked_rem(8)?).ok()?)?;
            let one = (byte >> shift) & 1;
            value = value.checked_mul(2)?.checked_add(u32::from(one))?;
            self.bit = self.bit.checked_add(1)?;
        }
        Some(value)
    }
}

/// Reads an array of at most `most` numbers, or `None` where it holds more.
///
/// **The bound is the caller's**, because the arrays here are counted in two different
/// units: `/Domain`, `/Range`, `/C0`, `/C1` and `/Size` scale with a function's
/// dimensionality, which [`MAX_VALUES`] bounds, while §7.10.4's `/Bounds` and `/Encode`
/// scale with its k, which [`MAX_FUNCTIONS`] does. One constant serving both is how four
/// shadings in a real document came to be refused, so the unit is named at every call site.
fn numbers(document: &Document, dict: &Dictionary, key: &str, most: usize) -> Option<Vec<f32>> {
    let array = document.get_key(dict, key);
    let items = array.as_array()?;
    if items.len() > most {
        return None;
    }
    Some(
        items
            .iter()
            // Each value's meaning is its place, so nothing is read past one that is no number.
            .map_while(|item| document.resolve(item).as_number().map(narrow))
            .collect(),
    )
}

/// Reads an array of at most `most` consecutive low/high pairs.
fn pairs(
    document: &Document,
    dict: &Dictionary,
    key: &str,
    most: usize,
) -> Option<Vec<(f32, f32)>> {
    let values = numbers(document, dict, key, most.saturating_mul(2))?;
    if values.is_empty() || values.len() % 2 != 0 {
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

fn clamp(value: f32, low: f32, high: f32) -> f32 {
    // A `NaN` input must not propagate into geometry; the domain's lower bound is as
    // good an answer as any and is finite.
    if value.is_nan() {
        return low;
    }
    if low <= high {
        value.clamp(low, high)
    } else {
        value.clamp(high, low)
    }
}

/// The last index of a sample table dimension holding `count` samples, Table 39's default
/// `/Encode` bound `Size − 1`.
fn last_index(count: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "grid sizes are bounded by MAX_SAMPLES"
    )]
    let last = count.saturating_sub(1) as f32;
    last
}

/// Maps `value` from one interval onto another: §7.10.1's `Interpolate`, which is the line
/// through `(from_low, to_low)` and `(from_high, to_high)` evaluated at `value`.
///
/// **Only an interval of width exactly zero is degenerate.** The formula divides by
/// `from_high − from_low` and states no tolerance, so a small nonzero domain such as `[0 1e-8]`
/// is as much an interval as `[0 1]`; a zero width has no line, and answers `to_low`, which is
/// §7.10.4's own answer for its one degenerate case ("x′ shall be defined to be Encode 0").
/// ADR 2963.
fn interpolate(value: f32, from_low: f32, from_high: f32, to_low: f32, to_high: f32) -> f32 {
    let span = from_high - from_low;
    // Exact, with no tolerance: the formula is undefined at zero width and nowhere else.
    if span == 0.0 {
        return to_low;
    }
    to_low + (value - from_low) * (to_high - to_low) / span
}

fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a function bound outside f32's range is not a bound"
    )]
    {
        value as f32
    }
}

/// One value on a type 4 function's operand stack.
///
/// ISO 32000-2 §7.10.5.1 states the whole of what a type 4 program computes with, and it is
/// three types rather than one:
///
/// > This subset is comprised of the following PostScript language features: … Expressions
/// > involving only integers, real numbers, and boolean values
///
/// **This stack holds typed values rather than `f32`**, because Annex B's own operand columns
/// need it. §B.3 types `eq` and `ne` as `any 1 any 2 … bool` — every
/// object, so a boolean *is* an operand there and the operator has to decide equality across the
/// types — while it types `gt`, `ge`, `lt` and `le` as `num 1 num 2`, `and`, `or`, `xor` and
/// `not` as `bool | int`, and `bitshift` as `int 1 shift`. A stack of numbers cannot tell those
/// apart: with a boolean stored as `1.0`, `true 1 eq` answers *true*, which is a colour decided
/// by a type confusion (`doc/QUORRA_FUNCTION_PAINT_BUILT.md` section 5; ADR 0371).
///
/// # Where a type is not what the operator asks for
///
/// §7.10.5.1's subset admits no value meaning *error*, so an operand of a type Annex B's line
/// does not admit cannot be refused the way PostScript refuses it. **The policy, stated once and
/// applied everywhere:** such an operand is *converted* by the reading that loses least — a
/// boolean is the 1 or 0 it stands for where a number is wanted (`Value::number`), a number is
/// false exactly when it is zero where a boolean is wanted (`Value::truth`), and a real is
/// truncated where an integer is wanted (`Value::integer`). The one operator this does not
/// touch is `eq`/`ne`, because there is nothing to convert: `any 1 any 2` admits both types
/// already, and the operator's own answer across them is that they are never equal.
///
/// One of those three directions is not a choice at all, and it is worth separating out: §7.3.3
/// states that
///
/// > Wherever a real number is expected, an integer may be used instead.
///
/// so an integer under `sin` or `div` is an ordinary operand rather than a tolerance. The same
/// clause's next sentence is why the other two directions are error cases and not readings — "A
/// real number shall not be present when an integer is expected" — and a file that does it
/// anyway is a file this viewer still has to draw.
///
/// **One operand class is outside this policy altogether.** `ge`, `gt`, `lt` and `le` are typed
/// `num 1 num 2` by §B.3 *and* by §7.10.5.2's normative deferral, so a boolean under one of them
/// has no reading that loses least — it has no reading. A program in which one provably reaches
/// such an operand is refused at parse time and its caller reports it;
/// `provable_error` is the whole argument, and ADR 0412 the decision. The conversion
/// above still answers where that walk could not decide, because an evaluator cannot raise
/// §7.10.5's error at a device pixel.
///
/// The alternative — answering the zero of the operator's result type, so that `true 0 gt` were
/// `false` rather than `1 > 0` — was considered and declined for two reasons. It puts a second
/// rule beside the one `div` by zero already follows, and it replaces an answer that is a
/// function of the operands with a constant, which is the ground ADR 0369 gave for `bitshift`'s
/// width and `round`'s tie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// An integer, which is what `idiv`, `mod`, `bitshift` and the bitwise operators are on.
    ///
    /// Held as `i32`, which is a width ISO 32000-2 does not state and this project therefore
    /// had to choose; PLRM3's 32 bits are the typical limit of one family of implementations
    /// rather than a requirement (ADR 3019). The choice decides the exact results of
    /// `bitshift` at the sign bit and past 31 places, and where an integer stops being one: a
    /// sum past 2³¹ becomes a real here rather than wrapping, which is the same direction the
    /// `f32` stack always went and is nearer to Annex C's "Integer values (such as object
    /// numbers) can often be expressed within 32 bits" than a 64-bit register would be. It also
    /// keeps a [`Value`] in eight bytes, which ADR 0371 measured: the operand stack is copied
    /// once per device pixel of a shading.
    Integer(i32),
    /// A real number, which every input is and most arithmetic produces.
    Real(f32),
    /// A boolean, which only `true`, `false` and the relational and boolean operators produce.
    Boolean(bool),
}

impl Value {
    /// The number this value denotes, for an operator Annex B types `num`.
    ///
    /// This is also how a value left on the stack is read back as an output. §7.10.5.3 requires
    /// the outputs to be numbers — "It shall be an error … for any of them to be objects other
    /// than numbers" — and the subset cannot raise that error, so a boolean output is the 1 or 0
    /// it stands for rather than a dropped operand.
    ///
    /// The real arm is written first here and in every match below it, because a type 4
    /// function's inputs are reals and most of what a program computes from them stays one: the
    /// census beside this crate found 3 328 of 7 360 programs writing no integer literal at all.
    /// ADR 0371 measured what the order is worth.
    fn number(self) -> f32 {
        match self {
            Self::Real(value) => value,
            #[expect(
                clippy::cast_precision_loss,
                reason = "an integer beyond f32's exact range is already meaningless as a colour"
            )]
            Self::Integer(value) => value as f32,
            Self::Boolean(value) => {
                if value {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    /// The integer this value denotes, for an operator Annex B types `int`.
    fn integer(self) -> i32 {
        match self {
            Self::Real(value) => to_integer(value),
            Self::Integer(value) => value,
            Self::Boolean(value) => i32::from(value),
        }
    }

    /// The integer this value *is*, or `None` for a real.
    ///
    /// The discriminator for `add`, `sub` and `mul`, whose §B.2 line — `num 1 num 2 … sum` —
    /// says nothing about the result's type, and for `and`, `or` and `xor`, whose §B.3 line
    /// makes the result's type the operands'. A boolean answers here because the policy above
    /// converts it to an integer rather than to a real: 1 and 0 are exact either way, and an
    /// integer is the type that keeps a later `not` meaning what §B.3's second column says.
    fn as_integer(self) -> Option<i32> {
        match self {
            Self::Real(_) => None,
            Self::Integer(value) => Some(value),
            Self::Boolean(value) => Some(i32::from(value)),
        }
    }

    /// The truth this value denotes, for `if` and `ifelse`, which §B.4 types `bool`.
    fn truth(self) -> bool {
        match self {
            Self::Boolean(value) => value,
            Self::Real(value) => value != 0.0,
            Self::Integer(value) => value != 0,
        }
    }

    /// Whether two values are the operands `eq` compares equal.
    ///
    /// §B.3 types `eq` as `any 1 any 2 … bool`, so it is defined *across* the subset's three
    /// types rather than on numbers alone, and a boolean and a number are two different objects
    /// however they are stored. Two numbers compare by value whatever their own types are, which
    /// is why the comparison is made in `f64`: an integer and a real are equal when they stand
    /// for the same number, and narrowing the integer first would make two distinct large
    /// integers equal.
    #[expect(
        clippy::float_cmp,
        reason = "the operator being implemented is exact equality; ADR 0369 priced the margin \
                  clippy suggests here and removed it"
    )]
    fn equals(self, other: Self) -> bool {
        match (self, other) {
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Boolean(_), _) | (_, Self::Boolean(_)) => false,
            (a, b) => a.as_f64() == b.as_f64(),
        }
    }

    /// The value as an `f64`, which holds every `i32` and every `f32` exactly — so two numbers
    /// of different types are compared without either being rounded first.
    fn as_f64(self) -> f64 {
        match self {
            Self::Real(value) => f64::from(value),
            Self::Integer(value) => f64::from(value),
            Self::Boolean(value) => f64::from(u8::from(value)),
        }
    }
}

/// One step of a compiled type 4 function.
///
/// The source is a PostScript expression, but only a fixed operator set is permitted and
/// there are no loops, so it compiles to a flat instruction list with explicit jumps.
/// That removes the interpreter's need for a call stack and makes non-termination
/// impossible by construction.
#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    /// Pushes a literal.
    Push(Value),
    /// Applies an operator.
    Operator(Operator),
    /// Pops a boolean; when false, jumps to the given instruction.
    JumpUnless(usize),
    /// Jumps unconditionally.
    Jump(usize),
}

/// The operators a type 4 function may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
#[expect(
    missing_docs,
    reason = "each variant is the PostScript operator it is named for"
)]
pub enum Operator {
    Abs,
    Add,
    Atan,
    Ceiling,
    Cos,
    Cvi,
    Cvr,
    Div,
    Exp,
    Floor,
    Idiv,
    Ln,
    Log,
    Mod,
    Mul,
    Neg,
    Round,
    Sin,
    Sqrt,
    Sub,
    Truncate,
    And,
    Bitshift,
    Eq,
    False,
    Ge,
    Gt,
    Le,
    Lt,
    Ne,
    Not,
    Or,
    True,
    Xor,
    Copy,
    Dup,
    Exch,
    Index,
    Pop,
    Roll,
}

/// One [`Instruction`] as the [`ProgramStep`] a device is handed, or `None` where it cannot be
/// expressed as one.
///
/// The two forms are one-to-one but for three things, and each is written out rather than
/// assumed:
///
/// - **A literal's type moves from the value into the instruction.** [`Value`] carries it here
///   because the evaluator's Annex B coercions need it at run time; a device's code generator
///   needs it before it writes a line, because §7.10.5.1's `not`, `and`, `or` and `xor` are
///   different operations on a boolean and on an integer (ADR 0371).
/// - **`true` and `false` are operators here and literals there.** Table 42 lists them as
///   operators because PostScript source has no other way to write a boolean down; a compiled
///   list does, so they lower to [`ProgramStep::PushBool`] and the device's vocabulary is one
///   variant shorter for it.
/// - **A jump target narrows to a `u32`.** The compiler's bound is `MAX_INSTRUCTIONS`, well
///   inside it, so the conversion cannot fail on anything this crate produced — and it is
///   written fallibly anyway rather than asserted in a comment, because the day it can fail is
///   the day a bound moved and nobody looked here.
///
/// **The match has no wildcard arm**, which is the point of writing it out: a Table 42 operator
/// added to [`Operator`] stops this compiling instead of silently reaching a device as nothing.
fn device_step(instruction: &Instruction) -> Option<ProgramStep> {
    let operator = |operator| Some(ProgramStep::Operator(operator));
    match instruction {
        Instruction::Push(Value::Integer(value)) => Some(ProgramStep::PushInt(*value)),
        Instruction::Push(Value::Real(value)) => Some(ProgramStep::PushReal(*value)),
        Instruction::Push(Value::Boolean(value)) => Some(ProgramStep::PushBool(*value)),
        Instruction::JumpUnless(target) => u32::try_from(*target)
            .ok()
            .map(|target| ProgramStep::JumpUnless { target }),
        Instruction::Jump(target) => u32::try_from(*target)
            .ok()
            .map(|target| ProgramStep::Jump { target }),
        Instruction::Operator(Operator::True) => Some(ProgramStep::PushBool(true)),
        Instruction::Operator(Operator::False) => Some(ProgramStep::PushBool(false)),
        Instruction::Operator(Operator::Abs) => operator(ProgramOperator::Abs),
        Instruction::Operator(Operator::Add) => operator(ProgramOperator::Add),
        Instruction::Operator(Operator::Atan) => operator(ProgramOperator::Atan),
        Instruction::Operator(Operator::Ceiling) => operator(ProgramOperator::Ceiling),
        Instruction::Operator(Operator::Cos) => operator(ProgramOperator::Cos),
        Instruction::Operator(Operator::Cvi) => operator(ProgramOperator::Cvi),
        Instruction::Operator(Operator::Cvr) => operator(ProgramOperator::Cvr),
        Instruction::Operator(Operator::Div) => operator(ProgramOperator::Div),
        Instruction::Operator(Operator::Exp) => operator(ProgramOperator::Exp),
        Instruction::Operator(Operator::Floor) => operator(ProgramOperator::Floor),
        Instruction::Operator(Operator::Idiv) => operator(ProgramOperator::Idiv),
        Instruction::Operator(Operator::Ln) => operator(ProgramOperator::Ln),
        Instruction::Operator(Operator::Log) => operator(ProgramOperator::Log),
        Instruction::Operator(Operator::Mod) => operator(ProgramOperator::Mod),
        Instruction::Operator(Operator::Mul) => operator(ProgramOperator::Mul),
        Instruction::Operator(Operator::Neg) => operator(ProgramOperator::Neg),
        Instruction::Operator(Operator::Round) => operator(ProgramOperator::Round),
        Instruction::Operator(Operator::Sin) => operator(ProgramOperator::Sin),
        Instruction::Operator(Operator::Sqrt) => operator(ProgramOperator::Sqrt),
        Instruction::Operator(Operator::Sub) => operator(ProgramOperator::Sub),
        Instruction::Operator(Operator::Truncate) => operator(ProgramOperator::Truncate),
        Instruction::Operator(Operator::And) => operator(ProgramOperator::And),
        Instruction::Operator(Operator::Bitshift) => operator(ProgramOperator::Bitshift),
        Instruction::Operator(Operator::Eq) => operator(ProgramOperator::Eq),
        Instruction::Operator(Operator::Ge) => operator(ProgramOperator::Ge),
        Instruction::Operator(Operator::Gt) => operator(ProgramOperator::Gt),
        Instruction::Operator(Operator::Le) => operator(ProgramOperator::Le),
        Instruction::Operator(Operator::Lt) => operator(ProgramOperator::Lt),
        Instruction::Operator(Operator::Ne) => operator(ProgramOperator::Ne),
        Instruction::Operator(Operator::Not) => operator(ProgramOperator::Not),
        Instruction::Operator(Operator::Or) => operator(ProgramOperator::Or),
        Instruction::Operator(Operator::Xor) => operator(ProgramOperator::Xor),
        Instruction::Operator(Operator::Copy) => operator(ProgramOperator::Copy),
        Instruction::Operator(Operator::Dup) => operator(ProgramOperator::Dup),
        Instruction::Operator(Operator::Exch) => operator(ProgramOperator::Exch),
        Instruction::Operator(Operator::Index) => operator(ProgramOperator::Index),
        Instruction::Operator(Operator::Pop) => operator(ProgramOperator::Pop),
        Instruction::Operator(Operator::Roll) => operator(ProgramOperator::Roll),
    }
}

/// The program's tokens, with §7.2.4's comments cut out one line at a time.
///
/// ISO 32000-2 §7.2.4 defines what a comment is, and its extent is the whole point:
///
/// > The comment consists of all characters after the PERCENT SIGN and up to but not including
/// > the end-of-
///
/// *line marker*, as Issue #759 (published on pdf-issues.pdfa.org) writes the defined term
/// in place of the printed one.
///
/// > PDF processors shall treat comments as single white-space characters for the purposes of
/// > lexical conversion … That is, a comment separates the token preceding it from the one
/// > following it.
///
/// So each line is cut at its first PERCENT SIGN and split on its own, which leaves the token
/// before the comment and the one after it apart: joining the cut lines without white space
/// between them would join those two tokens, which is the same defect one step smaller.
///
/// **Cutting at the first PERCENT SIGN is safe here and would not be in PostScript at large**,
/// and §7.10.5.1's own list of what the subset contains is why — it admits comments and denies
/// the one construction that could hide a PERCENT SIGN from this rule:
///
/// > This subset is comprised of the following PostScript language features: … No composite
/// > data structures (such as strings or arrays)
///
/// With no string literals in the language, no PERCENT SIGN in a type 4 program can be
/// anything but the start of a comment. §7.2.3's end-of-line marker is a CARRIAGE RETURN, a
/// LINE FEED or the two together, so the cut ends at either byte.
///
/// This is done *before* the program is split on white space, and that order is the whole fix:
/// splitting first destroys the line boundary the clause defines a comment by, and every
/// approximation available afterwards is wrong (ADR 0361). Skipping one token after the PERCENT
/// SIGN refuses a program
/// loudly when the word after the sign is not an operator (`% BBP Math for Pi` compiled `Math`)
/// and, worse, *silently compiles the rest of the comment's words as instructions* when they
/// happen to be numbers or operator names.
///
/// **The tokens borrow the program's text, and nothing is copied to make them** (review 2495, L05;
/// ADR 5810): the cut, the split on white space and the braces set apart are each a view of the
/// line before, where three whole-text copies were made before the first token was read.
///
/// §7.2.3's Table 1 is the white space, NUL included, and nothing else: `str`'s own
/// `split_whitespace` is Unicode's set, which leaves NUL inside a token and splits at a vertical
/// tab PDF does not count. The two braces are set apart from their neighbours, since §7.2.3
/// makes them delimiters within a type 4 program — `{2 mul}` is three tokens.
fn tokens_of(program: &str) -> impl Iterator<Item = &str> {
    program
        .split(['\r', '\n'])
        .map(|line| {
            line.find('%')
                .map_or(line, |at| line.get(..at).unwrap_or_default())
        })
        .flat_map(|line| {
            line.split(|character: char| {
                u8::try_from(character).is_ok_and(pdf_syntax::lexer::is_whitespace)
            })
        })
        .flat_map(|word| word.split_inclusive(['{', '}']))
        .flat_map(|part| {
            // not a repair: a part `split_inclusive` gave ends in its brace, or has none.
            let cut = part.len().saturating_sub(1);
            match part.get(cut..) {
                Some("{" | "}") => [part.get(..cut), part.get(cut..)],
                _ => [Some(part), None],
            }
        })
        .flatten()
        .filter(|token| !token.is_empty())
}

/// How many operands `operator` reads, given what is known of the stack under it.
///
/// `None` where the count `copy`, `index` or `roll` takes is not known at compile time, which is
/// the one thing that stops [`fold_constants`] from modelling the operand stack's depth — and it
/// gives up on the whole program when that happens rather than guessing, because a wrong depth
/// would make its `MAX_STACK` reasoning wrong.
///
/// Two compile-time walks need this and they know different things about a slot, so `counted`
/// is what each of them supplies: [`fold_constants`] knows a slot's [`Value`] or nothing, and
/// [`provable_error`] knows a slot's value, or only its type, or nothing. Both answer
/// `None` for a slot they cannot read a count out of, and both abandon the program when they do.
///
/// The three §B.5 counting operators are the reason this is a function of the stack rather than a
/// constant per operator: `n copy` reads `n` operands and the count, `n index` reads `n + 1` and
/// the count, and `n j roll` reads `n` and both of its own.
fn operand_demand<T: Copy>(
    operator: Operator,
    stack: &[T],
    counted: impl Fn(T) -> Option<i32>,
) -> Option<usize> {
    /// The literal at `depth` below the top, where the walk knows it and it is a count.
    fn count<T: Copy>(
        stack: &[T],
        depth: usize,
        counted: impl Fn(T) -> Option<i32>,
    ) -> Option<i32> {
        stack
            .len()
            .checked_sub(depth.checked_add(1)?)
            .and_then(|at| stack.get(at).copied())
            .and_then(counted)
    }
    Some(match operator {
        Operator::True | Operator::False => 0,
        Operator::Abs
        | Operator::Ceiling
        | Operator::Cos
        | Operator::Cvi
        | Operator::Cvr
        | Operator::Floor
        | Operator::Ln
        | Operator::Log
        | Operator::Neg
        | Operator::Not
        | Operator::Round
        | Operator::Sin
        | Operator::Sqrt
        | Operator::Truncate
        | Operator::Dup
        | Operator::Pop => 1,
        Operator::Add
        | Operator::Atan
        | Operator::Div
        | Operator::Exp
        | Operator::Idiv
        | Operator::Mod
        | Operator::Mul
        | Operator::Sub
        | Operator::And
        | Operator::Bitshift
        | Operator::Eq
        | Operator::Ge
        | Operator::Gt
        | Operator::Le
        | Operator::Lt
        | Operator::Ne
        | Operator::Or
        | Operator::Xor
        | Operator::Exch => 2,
        // A non-positive count makes each of these read nothing but its own operands, which is
        // what the arms in `apply_operator` do with one.
        Operator::Copy => usize::try_from(count(stack, 0, &counted)?)
            .unwrap_or(0)
            .saturating_add(1),
        Operator::Index => usize::try_from(count(stack, 0, &counted)?)
            .unwrap_or(0)
            .saturating_add(2),
        Operator::Roll => usize::try_from(count(stack, 1, &counted)?)
            .unwrap_or(0)
            .saturating_add(2),
    })
}

/// Replaces each run of instructions whose value is settled at compile time with that value.
///
/// # Why a compiled function is worth folding at all
///
/// ISO 32000-2 §8.7.4.5.2's type 1 shading evaluates its function **once per device pixel**, so a
/// subexpression built only from literals is recomputed a million times a frame for an answer that
/// never changes. `tmp/pi.pdf` is the witness this was written from: three blocks of the BBP series
/// for π, fifteen `div`s, three `exp`s and a `truncate`, every operand of every one of them a
/// literal — 94.09% of that page's rasterisation measured in `Function::eval_into`, and most of it
/// computing the constant 3141 again.
///
/// **And it decides where the shading is drawn.** ADR 0376 hands a type 4 program to the graphics
/// device where the device will state a bound on its disagreement with this evaluator; raster's
/// rule (their ADR 0053) refuses a program in which an operator WGSL 15.7.4.1 gives an error
/// budget — `div` at 2.5 ULP, `exp` through `exp2(y · log2(x))` — reaches one that turns a last-bit
/// difference into a whole unit. An operator whose operands are literals is not evaluated on the
/// device at all after this pass, so there is nothing for the two evaluations to disagree about,
/// and the rule admits the program with no part of it weakened. ADR 0406.
///
/// # What makes the answer the same in every bit
///
/// A run is folded only where it is a *closed island*: it starts with a literal push, contains no
/// jump and no jump target, never reads below the depth it started at, and ends with exactly one
/// value above that depth. Such a run is then evaluated by [`evaluate_postscript`] itself, on a
/// stack holding only the run's own values — the same instructions through the same operators in
/// the same order, so the value is the one the run would have produced in place.
///
/// Two things could make an isolated evaluation differ from an in-place one, and both are
/// [`MAX_STACK`]: a push is dropped at the ceiling, and `copy` declines above it. So the walk
/// models the operand stack's *absolute* depth and abandons the whole program the moment that
/// depth could reach the ceiling — after which neither guard can fire anywhere a fold happens.
/// Modelling the depth needs each `if`'s two arms to leave the same one, which is checked at the
/// join rather than assumed.
fn fold_constants(program: &[Instruction], inputs: usize) -> Option<Vec<Instruction>> {
    let mut is_target = vec![false; program.len().saturating_add(1)];
    // The depth a jump promises at its target, which is what makes the join checkable.
    let mut promised: Vec<Option<usize>> = vec![None; program.len().saturating_add(1)];
    for instruction in program {
        if let Instruction::Jump(target) | Instruction::JumpUnless(target) = instruction
            && let Some(slot) = is_target.get_mut(*target)
        {
            *slot = true;
        }
    }

    let mut stack: Vec<Option<Value>> = vec![None; inputs.min(MAX_VALUES)];
    let mut islands = Islands::default();
    let mut scratch: Vec<Value> = Vec::new();

    for (at, instruction) in program.iter().enumerate() {
        if is_target.get(at).copied().unwrap_or(false) {
            islands.close();
            // Two arms that leave different depths make the model wrong from here on, and a wrong
            // depth is what the ceiling reasoning above rests on. A value that survived a join
            // may have come from either arm, so nothing below it is known any more.
            match promised.get(at).copied().flatten() {
                Some(depth) if depth == stack.len() => stack.fill(None),
                _ => return None,
            }
        }
        match instruction {
            Instruction::Push(value) => {
                if stack.len() >= MAX_STACK {
                    return None;
                }
                islands.open(at, stack.len());
                stack.push(Some(*value));
            }
            Instruction::Operator(operator) => {
                // The window the operator reads, which is the whole stack where the program
                // reads past the bottom of it — §7.10.5.3's underflow, answered by
                // `EMPTY_STACK`. Running the operator over exactly that window is what makes
                // the depth this walk models the depth the evaluator will have: the length
                // `apply_operator` leaves is the length it leaves, whatever the arm does.
                let demand = operand_demand(*operator, &stack, |slot| slot.map(Value::integer))?;
                let below = stack.len().saturating_sub(demand);
                let known = stack.len() >= demand
                    && stack
                        .get(below..)
                        .is_some_and(|top| top.iter().all(Option::is_some));
                let folding = known && islands.holds(below);
                scratch.clear();
                scratch.extend(stack.drain(below..).map(|cell| cell.unwrap_or(EMPTY_STACK)));
                apply_operator(*operator, &mut scratch);
                if below.saturating_add(scratch.len()) > MAX_STACK {
                    return None;
                }
                if folding {
                    stack.extend(scratch.iter().copied().map(Some));
                } else {
                    islands.close();
                    stack.resize(below.saturating_add(scratch.len()), None);
                }
            }
            Instruction::JumpUnless(target) => {
                islands.close();
                stack.pop();
                promise(&mut promised, *target, stack.len())?;
            }
            Instruction::Jump(target) => {
                islands.close();
                promise(&mut promised, *target, stack.len())?;
                // Control does not fall through an unconditional jump, so the depth after it is
                // whatever reaches the next instruction — which the compiler only ever emits as
                // the target of the `JumpUnless` this `Jump` belongs to.
                let depth = promised.get(at.saturating_add(1)).copied().flatten()?;
                stack.clear();
                stack.resize(depth, None);
            }
        }
        islands.reached(at, &stack);
    }
    islands.close();

    let folds = islands.folds;
    (!folds.is_empty()).then(|| rewrite(program, &folds))
}

/// The constant islands [`fold_constants`] has found, and the one it is still extending.
#[derive(Default)]
struct Islands {
    /// Where the island being extended starts, and the operand-stack depth under it.
    open: Option<(usize, usize)>,
    /// The longest fold that island has reached: its first and last instruction, and its value.
    best: Option<(usize, usize, Value)>,
    /// The islands already closed, in program order.
    folds: Vec<(usize, usize, Value)>,
}

impl Islands {
    /// Begins an island at `at` over a stack `base` deep, where none is open.
    fn open(&mut self, at: usize, base: usize) {
        if self.open.is_none() {
            self.open = Some((at, base));
        }
    }

    /// Whether the open island's own values reach down to `depth`.
    fn holds(&self, depth: usize) -> bool {
        self.open.is_some_and(|(_, base)| depth >= base)
    }

    /// Notes that the island now stands as one value, where it does.
    fn reached(&mut self, at: usize, stack: &[Option<Value>]) {
        if let Some((from, base)) = self.open
            && stack.len() == base.saturating_add(1)
            && let Some(Some(value)) = stack.last().copied()
        {
            self.best = Some((from, at, value));
        }
    }

    /// Ends the open island, keeping the longest fold it reached.
    ///
    /// A fold of one instruction is not one: replacing a push with the same push is the identity,
    /// and emitting it would put every literal in the program through [`rewrite`] for nothing.
    fn close(&mut self) {
        if let Some((from, to, value)) = self.best.take()
            && to > from
        {
            self.folds.push((from, to, value));
        }
        self.open = None;
    }
}

/// One of the three types §7.10.5.1's subset admits.
///
/// > This subset is comprised of the following PostScript language features: … Expressions
/// > involving only integers, real numbers, and boolean values
///
/// The same three [`Value`] carries at run time, without the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    /// An integer.
    Integer,
    /// A real number.
    Real,
    /// A boolean.
    Boolean,
}

/// What [`provable_error`] knows about one slot of the operand stack.
///
/// Three rungs rather than two, which is what makes the walk worth running at all: a program
/// whose comparison reads a *computed* boolean — `x 0.5 gt 0 gt` — has no literal under the
/// second `gt`, and [`fold_constants`]' `Option<Value>` would say only that it does not know.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Slot {
    /// The value itself, computed from the program's own literals.
    Known(Value),
    /// Which of the three types the slot holds, but not which value.
    Sorted(Sort),
    /// Nothing.
    Unknown,
}

impl Slot {
    /// The type this slot certainly holds, or `None` where the walk cannot say.
    fn sort(self) -> Option<Sort> {
        match self {
            Self::Known(Value::Integer(_)) => Some(Sort::Integer),
            Self::Known(Value::Real(_)) => Some(Sort::Real),
            Self::Known(Value::Boolean(_)) => Some(Sort::Boolean),
            Self::Sorted(sort) => Some(sort),
            Self::Unknown => None,
        }
    }

    /// The count `copy`, `index` or `roll` would read here, which only a known value states.
    fn count(self) -> Option<i32> {
        match self {
            Self::Known(value) => Some(value.integer()),
            Self::Sorted(_) | Self::Unknown => None,
        }
    }

    /// Whether this slot is certainly a boolean.
    fn is_boolean(self) -> bool {
        self.sort() == Some(Sort::Boolean)
    }
}

/// The error the program **provably** commits, if any: first whether it applies `ge`, `gt`, `lt`
/// or `le` to a boolean operand, then the three §7.10.5.3 states (the last section below).
///
/// # The clause, and why this is a refusal rather than a conversion
///
/// §7.10.5.2 does not state the operators' semantics itself. It hands them over, and the deferral
/// is normative:
///
/// > The PostScript Language Reference, Third Edition shall define the semantics of these
/// > operators and all other syntax rules of the PostScript language.
///
/// That document is in clause 2, "Normative references", whose own preamble says the documents
/// listed there are "referred to in the text in such a way that some or all of their content
/// constitutes requirements of this document". So the operand types of `ge`, `gt`, `lt` and `le`
/// are a requirement of ISO 32000-2, stated by reference — and §B.3, informative and therefore
/// only corroborating, types the four the same way in its own operand column: `num 1 num 2 … bool`,
/// against `any 1 any 2` for `eq` and `ne` and `bool 1 | int 1 …` for `and`, `or`, `xor` and `not`.
/// Three operand classes in one table, distinguished on purpose. There is no silence here to fill.
///
/// A boolean under one of the four is therefore not an operand at all, and the referenced document
/// gives the operator no value there. [`Value`]'s conversion policy answers everywhere else because
/// the operand *has* a reading that loses least; here there is nothing to read. Trap 5's test says
/// which way that falls: the invented answer does not add a mark, it **substitutes** for the branch
/// the producer wrote, so the wrong colour is painted over the whole region the branch decides. The
/// same test refuses a type 0 function whose sample array is short (see `holds_the_sample_array`).
///
/// # Why it is decided here and not where the operator runs
///
/// [`EMPTY_STACK`] states the other half of this and states it for the underflow case: refusing at
/// run time would refuse a document that draws, and a report at run time would be one report per
/// device pixel of a shading. Both objections are to a *runtime* answer. This one is compile time —
/// once per `Function::parse`, on the program the file states — so it costs nothing per pixel, and
/// it leaves through [`FunctionError`], which every caller of `Function::parse` already reports.
///
/// # What "provably" means, and which way it errs
///
/// The walk is [`fold_constants`]' — the same forward pass, the same absolute-depth model, the
/// same abandonment where the depth stops being modellable — over [`Slot`] instead of
/// `Option<Value>`. It finds the ordering error **only** where a slot is certainly a boolean, and `Unknown`
/// wherever a type depends on a value the walk does not have:
///
/// - a join is a join of two arms, so every slot below it becomes [`Slot::Unknown`] rather than
///   being merged, which is what [`fold_constants`] does with the same reasoning;
/// - `add`, `sub`, `mul`, `abs`, `ceiling`, `floor`, `neg`, `round` and `truncate` answer a real
///   when an operand is one and otherwise an integer *or* a real, since `arithmetic2`'s
///   `checked_` arm falls back to a real on overflow — so the type is `Unknown` there;
/// - a count `copy`, `index` or `roll` takes that is not a known value abandons the program,
///   because the depth below it is no longer modelled.
///
/// So it under-approximates, deliberately: a program it cannot decide is a program it admits. That
/// is the direction with no cost — a departure it misses is drawn exactly as it was drawn before —
/// where the other direction would refuse a document over an analysis this project wrote.
///
/// `inputs` is `/Domain`'s pair count, because §7.10.5.3 makes the input variables the initial
/// operand stack and `Function::eval_into` pushes each of them as a [`Value::Real`].
///
/// # The other errors §7.10.5.3 states, and why the same walk proves them
///
/// > It shall be an error for the number of remaining operands to differ from the number of
/// > output variables specified by Range or for any of them to be objects other than numbers.
///
/// > … it shall be an error to overflow the stack.
///
/// A walk that reaches the end without abandoning has modelled the depth exactly on every path —
/// every join it passed was a join of two arms of equal depth — so a final depth other than
/// `outputs` is the error on every run. A slot certainly boolean at the end was pushed after the
/// last join, so on every run too. An overflow is proven only where the instruction that meets it
/// lies outside every conditional arm ([`unconditional`]); one inside an arm is an error of some
/// runs and is left to the evaluator, which records it ([`EvaluationFault`]). `outputs` is
/// `/Range`'s pair count, `None` where the function states no `/Range`.
fn provable_error(
    program: &[Instruction],
    inputs: usize,
    outputs: Option<usize>,
) -> Option<ProvenError> {
    let mut is_target = vec![false; program.len().saturating_add(1)];
    let mut promised: Vec<Option<usize>> = vec![None; program.len().saturating_add(1)];
    for instruction in program {
        if let Instruction::Jump(target) | Instruction::JumpUnless(target) = instruction
            && let Some(slot) = is_target.get_mut(*target)
        {
            *slot = true;
        }
    }
    let unconditional = unconditional(program);

    let mut stack: Vec<Slot> = vec![Slot::Sorted(Sort::Real); inputs.min(MAX_VALUES)];
    let mut window: Vec<Slot> = Vec::new();

    for (at, instruction) in program.iter().enumerate() {
        if is_target.get(at).copied().unwrap_or(false) {
            match promised.get(at).copied().flatten() {
                Some(depth) if depth == stack.len() => stack.fill(Slot::Unknown),
                _ => return None,
            }
        }
        let on_every_path = unconditional.get(at).copied().unwrap_or(false);
        match instruction {
            Instruction::Push(value) => {
                if stack.len() >= MAX_STACK {
                    return on_every_path.then_some(ProvenError::Overflow);
                }
                stack.push(Slot::Known(*value));
            }
            Instruction::Operator(operator) => {
                if on_every_path && overflows_sorts(*operator, &stack) {
                    return Some(ProvenError::Overflow);
                }
                let demand = operand_demand(*operator, &stack, Slot::count)?;
                let below = stack.len().saturating_sub(demand);
                window.clear();
                window.extend(stack.drain(below..));
                if matches!(
                    operator,
                    Operator::Ge | Operator::Gt | Operator::Le | Operator::Lt
                ) {
                    let (a, b) = ordering_operands(&window);
                    if a.is_boolean() || b.is_boolean() {
                        return Some(ProvenError::OrderingOnBoolean);
                    }
                }
                apply_sorts(*operator, &mut window);
                // One rung stricter than [`fold_constants`]' `>`: at the ceiling itself the
                // evaluator's own `dup` and `copy` guards start declining where this walk does
                // not, and a depth that has stopped matching is a slot read at the wrong place.
                if below.saturating_add(window.len()) >= MAX_STACK {
                    return None;
                }
                stack.extend(window.iter().copied());
            }
            Instruction::JumpUnless(target) => {
                stack.pop();
                promise(&mut promised, *target, stack.len())?;
            }
            Instruction::Jump(target) => {
                promise(&mut promised, *target, stack.len())?;
                let depth = promised.get(at.saturating_add(1)).copied().flatten()?;
                stack.clear();
                stack.resize(depth, Slot::Unknown);
            }
        }
    }
    // A branch whose arm runs to the end of the program joins there, after the last instruction.
    if is_target.get(program.len()).copied().unwrap_or(false) {
        match promised.get(program.len()).copied().flatten() {
            Some(depth) if depth == stack.len() => stack.fill(Slot::Unknown),
            _ => return None,
        }
    }
    if outputs.is_some_and(|outputs| outputs != stack.len()) {
        return Some(ProvenError::OutputCount);
    }
    stack
        .iter()
        .any(|slot| slot.is_boolean())
        .then_some(ProvenError::BooleanOutput)
}

/// What [`provable_error`] proves of a program, each one a `shall` of §7.10.5.2 or §7.10.5.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProvenError {
    /// `ge`, `gt`, `lt` or `le` reads a boolean operand (§7.10.5.2's deferral to PLRM3).
    OrderingOnBoolean,
    /// The program leaves a different number of values than `/Range` declares.
    OutputCount,
    /// The program leaves a boolean as an output.
    BooleanOutput,
    /// The program overflows the operand stack on every run.
    Overflow,
}

impl ProvenError {
    /// The refusal's detail, for [`FunctionError::Malformed`].
    const fn detail(self) -> &'static str {
        match self {
            Self::OrderingOnBoolean => "ge, gt, lt or le on a boolean operand (§7.10.5.2)",
            Self::OutputCount => {
                "the program leaves a different number of values than /Range declares (§7.10.5.3)"
            }
            Self::BooleanOutput => "the program leaves a boolean as an output (§7.10.5.3)",
            Self::Overflow => "the program overflows the operand stack (§7.10.5.3)",
        }
    }
}

/// Whether **no** input can make `program` meet one of §7.10.5.3's three run-time errors.
///
/// > It shall be an error for the number of remaining operands to differ from the number of
/// > output variables specified by Range or for any of them to be objects other than numbers.
///
/// > … it shall be an error to overflow the stack.
///
/// [`provable_error`] asks the opposite question — whether *every* run errs — over the same
/// forward walk, and this one keeps what that one discards at a join: where two arms meet, each
/// slot keeps what both arms agree on ([`joined`]) rather than becoming [`Slot::Unknown`]. So the
/// depth is exact at every instruction of every path (two arms of different depths end the walk),
/// an overflow is a push or an operator that finds that depth at [`MAX_STACK`], and the end is
/// checked as the clause states it: `outputs` slots, each certainly a number.
///
/// Within this walk a slot that is certainly a number but not certainly which kind is held as a
/// real (`Sorted(Sort::Real)`), where [`provable_error`] would hold it as `Unknown`. That is
/// sound for the three questions asked here: whether [`apply_sorts`] answers a boolean never turns
/// on an integer against a real, a count is read only from a [`Slot::Known`], and the end asks
/// only "a number". It is what keeps `{ 1 } { 0 } ifelse add`, a sum of integers that `arithmetic2`
/// may answer as a real on overflow, a number rather than a slot of no type.
///
/// It errs in one direction only: `false` is "a run may fault, or the walk could not tell" — a
/// count `copy`, `index` or `roll` reads that is not a known value ([`operand_demand`]), arms of
/// different depths, a slot that may be a boolean at the end — and `true` is a proof over every
/// path. That is the direction [`Function::device_program`] needs: a device records none of the
/// three, so it is handed only a program none of them can reach (ADR 2940).
fn faults_excluded(program: &[Instruction], inputs: usize, outputs: usize) -> bool {
    let mut promised: Vec<Option<Vec<Slot>>> = vec![None; program.len().saturating_add(1)];
    let mut stack: Vec<Slot> = vec![Slot::Sorted(Sort::Real); inputs.min(MAX_VALUES)];
    let mut window: Vec<Slot> = Vec::new();
    for (at, instruction) in program.iter().enumerate() {
        if let Some(arm) = promised.get_mut(at).and_then(Option::take)
            && !joined(&mut stack, &arm)
        {
            return false;
        }
        match instruction {
            Instruction::Push(value) => {
                if stack.len() >= MAX_STACK {
                    return false;
                }
                stack.push(Slot::Known(*value));
            }
            Instruction::Operator(operator) => {
                if overflows_sorts(*operator, &stack) {
                    return false;
                }
                let Some(demand) = operand_demand(*operator, &stack, Slot::count) else {
                    return false;
                };
                let below = stack.len().saturating_sub(demand);
                window.clear();
                window.extend(stack.drain(below..));
                apply_sorts(*operator, &mut window);
                // `arithmetic1` and `arithmetic2` answer an integer or a real, never a boolean.
                if matches!(
                    operator,
                    Operator::Abs
                        | Operator::Add
                        | Operator::Ceiling
                        | Operator::Floor
                        | Operator::Mul
                        | Operator::Neg
                        | Operator::Round
                        | Operator::Sub
                        | Operator::Truncate
                ) && let Some(result @ Slot::Unknown) = window.last_mut()
                {
                    *result = Slot::Sorted(Sort::Real);
                }
                // [`provable_error`]'s rung: at the ceiling the evaluator's own `dup` and
                // `copy` guards decline where [`apply_sorts`] does not.
                if below.saturating_add(window.len()) >= MAX_STACK {
                    return false;
                }
                stack.extend(window.iter().copied());
            }
            // The condition is popped (an empty stack answers `EMPTY_STACK`), and the arm not
            // taken resumes at the target with the stack as it is now.
            Instruction::JumpUnless(target) => {
                stack.pop();
                if !promise_stack(&mut promised, *target, &stack) {
                    return false;
                }
            }
            // The end of an `ifelse`'s first arm: it resumes at the target, and the second arm
            // starts from what its `JumpUnless` left.
            Instruction::Jump(target) => {
                if !promise_stack(&mut promised, *target, &stack) {
                    return false;
                }
                match promised
                    .get_mut(at.saturating_add(1))
                    .and_then(Option::take)
                {
                    Some(second) => stack = second,
                    None => return false,
                }
            }
        }
    }
    if let Some(arm) = promised.get_mut(program.len()).and_then(Option::take)
        && !joined(&mut stack, &arm)
    {
        return false;
    }
    stack.len() == outputs
        && stack
            .iter()
            .all(|slot| matches!(slot.sort(), Some(Sort::Integer | Sort::Real)))
}

/// Records the stack a jump leaves at its target for [`faults_excluded`], joining it with one an
/// earlier jump left there; `false` where the two have different depths.
fn promise_stack(promised: &mut [Option<Vec<Slot>>], target: usize, stack: &[Slot]) -> bool {
    let Some(slot) = promised.get_mut(target) else {
        return false;
    };
    match slot {
        None => {
            *slot = Some(stack.to_vec());
            true
        }
        Some(already) => joined(already, stack),
    }
}

/// `stack` where two arms meet, keeping in each slot what both say of it: the value where they
/// agree on it, else the type, else — for an integer against a real — a number, held as a real
/// (see [`faults_excluded`]). `false`, and `stack` unchanged, where the depths differ.
fn joined(stack: &mut [Slot], other: &[Slot]) -> bool {
    if stack.len() != other.len() {
        return false;
    }
    for (slot, theirs) in stack.iter_mut().zip(other) {
        *slot = match (slot.sort(), theirs.sort()) {
            _ if *slot == *theirs => *slot,
            (Some(mine), Some(their)) if mine == their => Slot::Sorted(mine),
            (Some(Sort::Integer | Sort::Real), Some(Sort::Integer | Sort::Real)) => {
                Slot::Sorted(Sort::Real)
            }
            _ => Slot::Unknown,
        };
    }
    true
}

/// Which instructions run on every path through `program`: those outside every arm of an `if`
/// or `ifelse`.
///
/// [`compile_block`] lays a conditional out as a `JumpUnless` over its first arm and, for
/// `ifelse`, a `Jump` over its second, both forward; so an instruction strictly between a jump and
/// its target is in an arm, and every other one is on every path. One pass with a running count
/// of the arms open at each index.
fn unconditional(program: &[Instruction]) -> Vec<bool> {
    let mut opened = vec![0_i64; program.len().saturating_add(2)];
    for (at, instruction) in program.iter().enumerate() {
        if let Instruction::Jump(target) | Instruction::JumpUnless(target) = instruction
            && *target > at.saturating_add(1)
        {
            if let Some(slot) = opened.get_mut(at.saturating_add(1)) {
                *slot = slot.saturating_add(1);
            }
            if let Some(slot) = opened.get_mut(*target) {
                *slot = slot.saturating_sub(1);
            }
        }
    }
    let mut open = 0_i64;
    (0..program.len())
        .map(|at| {
            open = open.saturating_add(opened.get(at).copied().unwrap_or(0));
            open == 0
        })
        .collect()
}

/// [`overflows`] over types: whether the operator certainly finds no room at this depth, which
/// for `copy` needs the count to be a known value.
fn overflows_sorts(operator: Operator, stack: &[Slot]) -> bool {
    match operator {
        Operator::Dup => !stack.is_empty() && stack.len() >= MAX_STACK,
        Operator::True | Operator::False => stack.len() >= MAX_STACK,
        Operator::Copy => {
            stack
                .last()
                .and_then(|slot| slot.count())
                .is_some_and(|count| {
                    count > 0
                        && stack.len().saturating_sub(1).saturating_add(
                            usize::try_from(count).unwrap_or(MAX_STACK).min(MAX_STACK),
                        ) > MAX_STACK
                })
        }
        _ => false,
    }
}

/// The two operands `binary` in [`apply_operator`] would hand a comparison, given its window.
///
/// A window shorter than two is §7.10.5.3's underflow, which the evaluator answers from
/// [`EMPTY_STACK`] — an integer, so a short window never carries a boolean into the test.
fn ordering_operands(window: &[Slot]) -> (Slot, Slot) {
    let empty = Slot::Known(EMPTY_STACK);
    let b = window.last().copied().unwrap_or(empty);
    let a = window
        .len()
        .checked_sub(2)
        .and_then(|at| window.get(at).copied())
        .unwrap_or(empty);
    (a, b)
}

/// [`apply_operator`] over types instead of values, on the window the operator reads.
///
/// Every arm mirrors its opposite number's *shape* — the same pops, the same pushes, the same
/// guards — so that the depth this leaves is the depth the evaluator leaves; only the values are
/// replaced by what can be said about their types. The match has no wildcard arm for the reason
/// [`device_step`]'s has none: a Table 42 operator added to [`Operator`] stops this compiling
/// rather than silently reaching the walk as nothing.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per PostScript operator, beside the evaluator it mirrors"
)]
fn apply_sorts(operator: Operator, stack: &mut Vec<Slot>) {
    /// Pops one slot, or the underflow [`EMPTY_STACK`] answers.
    fn pop(stack: &mut Vec<Slot>) -> Slot {
        stack.pop().unwrap_or(Slot::Known(EMPTY_STACK))
    }
    /// A one-operand operator, applied where its operand already is.
    fn unary(stack: &mut Vec<Slot>, apply: impl Fn(Slot) -> Slot) {
        match stack.last_mut() {
            Some(slot) => *slot = apply(*slot),
            None => stack.push(apply(Slot::Known(EMPTY_STACK))),
        }
    }
    /// A two-operand operator, applied where its first operand already is.
    fn binary(stack: &mut Vec<Slot>, apply: impl Fn(Slot, Slot) -> Slot) {
        let b = pop(stack);
        match stack.last_mut() {
            Some(slot) => *slot = apply(*slot, b),
            None => stack.push(apply(Slot::Known(EMPTY_STACK), b)),
        }
    }
    /// A slot of a stated type.
    fn sorted(sort: Sort) -> Slot {
        Slot::Sorted(sort)
    }
    /// [`arithmetic1`]'s and `arithmetic2`'s result type, which only a real operand settles.
    ///
    /// With no real among the operands the answer is an integer *unless* the `checked_` arm
    /// overflows, and whether it does is a fact about the values.
    fn arithmetic(a: Slot, b: Slot) -> Slot {
        if a.sort() == Some(Sort::Real) || b.sort() == Some(Sort::Real) {
            sorted(Sort::Real)
        } else {
            Slot::Unknown
        }
    }
    /// [`logic`]'s result type: two booleans answer a boolean and anything else an integer.
    fn logic(a: Slot, b: Slot) -> Slot {
        match (a.sort(), b.sort()) {
            (Some(Sort::Boolean), Some(Sort::Boolean)) => sorted(Sort::Boolean),
            (Some(Sort::Integer | Sort::Real), _) | (_, Some(Sort::Integer | Sort::Real)) => {
                sorted(Sort::Integer)
            }
            _ => Slot::Unknown,
        }
    }

    match operator {
        Operator::Abs
        | Operator::Ceiling
        | Operator::Floor
        | Operator::Neg
        | Operator::Round
        | Operator::Truncate => unary(stack, |a| arithmetic(a, a)),
        Operator::Add | Operator::Mul | Operator::Sub => binary(stack, arithmetic),
        Operator::Atan | Operator::Div | Operator::Exp => {
            binary(stack, |_, _| sorted(Sort::Real));
        }
        Operator::Cos
        | Operator::Cvr
        | Operator::Ln
        | Operator::Log
        | Operator::Sin
        | Operator::Sqrt => unary(stack, |_| sorted(Sort::Real)),
        Operator::Cvi => unary(stack, |_| sorted(Sort::Integer)),
        Operator::Idiv | Operator::Mod | Operator::Bitshift => {
            binary(stack, |_, _| sorted(Sort::Integer));
        }
        Operator::And | Operator::Or | Operator::Xor => binary(stack, logic),
        Operator::Not => unary(stack, |a| match a.sort() {
            Some(Sort::Boolean) => sorted(Sort::Boolean),
            Some(Sort::Integer | Sort::Real) => sorted(Sort::Integer),
            None => Slot::Unknown,
        }),
        Operator::Eq | Operator::Ge | Operator::Gt | Operator::Le | Operator::Lt | Operator::Ne => {
            binary(stack, |_, _| sorted(Sort::Boolean));
        }
        Operator::True | Operator::False => stack.push(sorted(Sort::Boolean)),
        Operator::Pop => {
            stack.pop();
        }
        Operator::Dup => {
            if let Some(top) = stack.last().copied()
                && stack.len() < MAX_STACK
            {
                stack.push(top);
            }
        }
        Operator::Exch => {
            let len = stack.len();
            if len >= 2 {
                stack.swap(len.saturating_sub(1), len.saturating_sub(2));
            }
        }
        // §B.5's counting operators. Their own count is a known value or [`operand_demand`] has
        // already abandoned the program, so the `unwrap_or` below is unreachable rather than a
        // default — except for `roll`'s *second* number, which the demand does not read.
        Operator::Copy => {
            let count = pop(stack).count().unwrap_or(0);
            if count <= 0 {
                return;
            }
            let count = usize::try_from(count).unwrap_or(MAX_STACK).min(MAX_STACK);
            let start = stack.len().saturating_sub(count);
            if stack.len().saturating_add(count) > MAX_STACK {
                return;
            }
            stack.extend_from_within(start..);
        }
        Operator::Index => {
            let n = pop(stack).count().unwrap_or(0);
            if n < 0 {
                stack.push(Slot::Known(EMPTY_STACK));
                return;
            }
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            let value = stack
                .len()
                .checked_sub(n.saturating_add(1))
                .and_then(|at| stack.get(at).copied())
                .unwrap_or(Slot::Known(EMPTY_STACK));
            stack.push(value);
        }
        Operator::Roll => {
            let shift = pop(stack).count();
            let count = pop(stack).count().unwrap_or(0);
            if count <= 0 {
                return;
            }
            let count = usize::try_from(count)
                .unwrap_or(usize::MAX)
                .min(stack.len());
            let start = stack.len().saturating_sub(count);
            let Some(window) = stack.get_mut(start..) else {
                return;
            };
            if count == 0 {
                return;
            }
            // A rotation by an amount the walk does not know is a permutation of the window it
            // cannot follow, and the *length* is all it can still be sure of. Every slot in the
            // window is forgotten rather than moved — the one place where a slot loses what was
            // known about it without a join.
            let Some(shift) = shift else {
                window.fill(Slot::Unknown);
                return;
            };
            let count_i = i32::try_from(count).unwrap_or(1);
            let amount = shift.rem_euclid(count_i);
            let amount = usize::try_from(amount).unwrap_or(0);
            window.rotate_right(amount);
        }
    }
}

/// Records the depth a jump leaves at its target, refusing where two jumps disagree.
fn promise(promised: &mut [Option<usize>], target: usize, depth: usize) -> Option<()> {
    match promised.get_mut(target)? {
        slot @ None => {
            *slot = Some(depth);
            Some(())
        }
        Some(already) if *already == depth => Some(()),
        Some(_) => None,
    }
}

/// The program with each fold replaced by one push, and every jump moved to where it now points.
fn rewrite(program: &[Instruction], folds: &[(usize, usize, Value)]) -> Vec<Instruction> {
    let mut moved = vec![usize::MAX; program.len().saturating_add(1)];
    let mut out: Vec<Instruction> = Vec::with_capacity(program.len());
    let mut folds = folds.iter().peekable();
    let mut at = 0usize;
    while at < program.len() {
        if let Some((from, to, value)) = folds.peek().copied()
            && *from == at
        {
            folds.next();
            for index in *from..=*to {
                if let Some(slot) = moved.get_mut(index) {
                    *slot = out.len();
                }
            }
            out.push(Instruction::Push(*value));
            at = to.saturating_add(1);
            continue;
        }
        if let Some(slot) = moved.get_mut(at) {
            *slot = out.len();
        }
        out.push(program[at].clone());
        at = at.saturating_add(1);
    }
    if let Some(slot) = moved.last_mut() {
        *slot = out.len();
    }
    for instruction in &mut out {
        if let Instruction::Jump(target) | Instruction::JumpUnless(target) = instruction {
            *target = moved.get(*target).copied().unwrap_or(usize::MAX);
        }
    }
    out
}

/// Compiles a type 4 program into a flat instruction list.
///
/// ISO 32000-2 §7.10.5.2 states the syntax the tokens are read under: the operand syntax
/// "shall follow PDF conventions rather than PostScript language conventions", and
///
/// > The entire code stream defining the function shall be enclosed in braces { }
///
/// with braces also delimiting `if` and `ifelse`'s expressions. Braces are therefore spaced
/// apart from their neighbours before the split, since §7.2.3 makes them delimiters rather
/// than white space — `{2 mul}` is three tokens.
///
/// **That sentence of §7.2.3 is about this function and nowhere else**, which is why the split
/// is here rather than in `pdf_syntax::Lexer`: the two braces are additional delimiters *within
/// Type 4 PostScript calculator functions*, and the general lexer therefore treats them as the
/// regular characters they are everywhere else (`pdf_syntax::lexer::is_delimiter`). A type 4
/// program is the one place in a document where they delimit, and it does not reach that lexer.
fn compile_postscript(source: &[u8]) -> Result<Vec<Instruction>, FunctionError> {
    let text = String::from_utf8_lossy(source);
    let mut tokens = tokens_of(&text).peekable();

    // The whole program is wrapped in one pair of braces, which is consumed here so the
    // body compiles as a plain sequence.
    if tokens.peek() == Some(&"{") {
        tokens.next();
    }

    let mut out = Vec::new();
    compile_block(&mut tokens, &mut out, 0)?;
    Ok(out)
}

/// Bounds the program, so a hostile stream cannot compile to an enormous list.
const MAX_INSTRUCTIONS: usize = 1 << 16;

/// Appends `instruction`, or refuses the program at the first instruction past
/// [`MAX_INSTRUCTIONS`]: asked at every push rather than once the whole program had been compiled,
/// which held every instruction of a refused program first (review 2495, L05; ADR 5810). The
/// refusal is [`FUNCTION_PROGRAM_INSTRUCTIONS`]'s cut, a bound of this reader's named like the
/// function tree's own rather than a malformed program (ADR 6010).
fn push(out: &mut Vec<Instruction>, instruction: Instruction) -> Result<(), FunctionError> {
    if out.len() >= MAX_INSTRUCTIONS {
        return Err(FunctionError::from(instructions_cut()));
    }
    out.push(instruction);
    Ok(())
}

/// The cut a program's stream past [`MAX_PROGRAM_BYTES`] makes, `spent` bytes against it,
/// recorded on `document`'s channel and returned as the refusal.
fn program_bytes_cut(document: &Document, spent: usize) -> FunctionError {
    // not a repair: counts of this reader's own bound, which saturate rather than wrap.
    let cut = Cut {
        bound: &FUNCTION_PROGRAM_BYTES,
        at: Site::WholeFile,
        spent: u64::try_from(spent).unwrap_or(u64::MAX),
        limit: u64::try_from(MAX_PROGRAM_BYTES).unwrap_or(u64::MAX),
    };
    document.record_cut(cut);
    FunctionError::from(cut)
}

/// The cut a program past [`MAX_INSTRUCTIONS`] makes: the instruction that did not fit charged
/// against the bound, for the whole file as the function tree's bounds are.
fn instructions_cut() -> Cut {
    // not a repair: counts of this reader's own bound, which saturate rather than wrap.
    Cut {
        bound: &FUNCTION_PROGRAM_INSTRUCTIONS,
        at: Site::WholeFile,
        spent: u64::try_from(MAX_INSTRUCTIONS.saturating_add(1)).unwrap_or(u64::MAX),
        limit: u64::try_from(MAX_INSTRUCTIONS).unwrap_or(u64::MAX),
    }
}

/// Compiles until the closing brace of the current block.
fn compile_block<'a>(
    tokens: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
    out: &mut Vec<Instruction>,
    depth: usize,
) -> Result<(), FunctionError> {
    /// Bounds `{}` nesting, since each level recurses.
    const MAX_DEPTH: usize = 32;

    if depth > MAX_DEPTH {
        return Err(FunctionError::Malformed {
            detail: "procedures nested too deeply".to_owned(),
        });
    }

    while let Some(token) = tokens.next() {
        match token {
            "}" => return Ok(()),
            "{" => {
                // A procedure, which must be followed by another procedure and `ifelse`,
                // or by `if`. Both are compiled to jumps around the bodies.
                let jump_unless = out.len();
                push(out, Instruction::JumpUnless(0))?;
                compile_block(tokens, out, depth.saturating_add(1))?;

                match tokens.next() {
                    Some("if") => {
                        let target = out.len();
                        set_jump(out, jump_unless, target)?;
                    }
                    Some("{") => {
                        let jump_over = out.len();
                        push(out, Instruction::Jump(0))?;
                        let else_start = out.len();
                        set_jump(out, jump_unless, else_start)?;
                        compile_block(tokens, out, depth.saturating_add(1))?;
                        match tokens.next() {
                            Some("ifelse") => {
                                let target = out.len();
                                set_jump(out, jump_over, target)?;
                            }
                            other => {
                                return Err(FunctionError::Malformed {
                                    detail: format!("expected ifelse, found {other:?}"),
                                });
                            }
                        }
                    }
                    other => {
                        return Err(FunctionError::Malformed {
                            detail: format!("expected if or a second procedure, found {other:?}"),
                        });
                    }
                }
            }
            _ => push(out, compile_token(token)?)?,
        }
    }
    Ok(())
}

fn set_jump(out: &mut [Instruction], at: usize, target: usize) -> Result<(), FunctionError> {
    match out.get_mut(at) {
        Some(Instruction::JumpUnless(slot) | Instruction::Jump(slot)) => {
            *slot = target;
            Ok(())
        }
        _ => Err(FunctionError::Malformed {
            detail: "jump target lost".to_owned(),
        }),
    }
}

/// Compiles one token: a literal, or one of Table 42's operators.
///
/// **Which literals are integers is a question ISO 32000-2 answers itself**, and it is the one
/// place §7.10.5.2 does not defer: "The operand syntax for Type 4 functions shall follow PDF
/// conventions rather than PostScript language conventions." §7.3.2 and §7.3.3 are those
/// conventions — an integer object is written as digits with an optional sign, and a real
/// carries a PERIOD — so `1` is an integer and `1.0` is a real, and [`Value`] can tell `not`'s
/// two meanings apart on the strength of what the file wrote.
///
/// Two edges are choices rather than readings, and both fall out of trying `i32` first. §7.3.3
/// forbids a *writer* the PostScript exponential form, so `1e-8` is not a PDF number and this
/// reads it as a real rather than refusing the whole function over a lexical detail with one
/// obvious meaning. And an integer too large for an `i32` becomes a real, which is what §7.3.3's
/// own sentence about the limits of the machine leaves a processor to do.
///
/// **A third edge is not a choice** (ADR 0733). `f32::from_str` also accepts `inf`, `infinity`
/// and `NaN`, and §7.3.3 has no such form, Table 42 has no operator of any of those names, so
/// the token is neither a literal nor an operator and the function is malformed. Requiring a
/// decimal digit is §7.3.3's own test — both of its forms are "one or more decimal digits" — and
/// it sends such a token to the operator match below, which refuses it and says so. It is the
/// same reading `pdf_syntax::Lexer` makes of a run holding no digit (ADR 0303), and the reason it
/// matters more here than there is that a function is a mapping over a whole domain: an infinity
/// pushed onto the stack leaves through the arithmetic as a `NaN` in a colour component.
fn compile_token(token: &str) -> Result<Instruction, FunctionError> {
    if token.bytes().any(|byte| byte.is_ascii_digit()) {
        if let Ok(value) = token.parse::<i32>() {
            return Ok(Instruction::Push(Value::Integer(value)));
        }
        if let Ok(value) = token.parse::<f32>() {
            // §7.3.3 says the range "may be limited by the internal representations used in the
            // computer", so a magnitude beyond this one is bounded rather than propagated —
            // `pdf_syntax::lexer`'s `within_the_representation` makes the same reading of the
            // same sentence, and an infinity here would reach a colour component as a `NaN`.
            return Ok(Instruction::Push(Value::Real(if value.is_finite() {
                value
            } else if value.is_sign_negative() {
                -f32::MAX
            } else {
                f32::MAX
            })));
        }
    }
    let operator = match token {
        "abs" => Operator::Abs,
        "add" => Operator::Add,
        "atan" => Operator::Atan,
        "ceiling" => Operator::Ceiling,
        "cos" => Operator::Cos,
        "cvi" => Operator::Cvi,
        "cvr" => Operator::Cvr,
        "div" => Operator::Div,
        "exp" => Operator::Exp,
        "floor" => Operator::Floor,
        "idiv" => Operator::Idiv,
        "ln" => Operator::Ln,
        "log" => Operator::Log,
        "mod" => Operator::Mod,
        "mul" => Operator::Mul,
        "neg" => Operator::Neg,
        "round" => Operator::Round,
        "sin" => Operator::Sin,
        "sqrt" => Operator::Sqrt,
        "sub" => Operator::Sub,
        "truncate" => Operator::Truncate,
        "and" => Operator::And,
        "bitshift" => Operator::Bitshift,
        "eq" => Operator::Eq,
        "false" => Operator::False,
        "ge" => Operator::Ge,
        "gt" => Operator::Gt,
        "le" => Operator::Le,
        "lt" => Operator::Lt,
        "ne" => Operator::Ne,
        "not" => Operator::Not,
        "or" => Operator::Or,
        "true" => Operator::True,
        "xor" => Operator::Xor,
        "copy" => Operator::Copy,
        "dup" => Operator::Dup,
        "exch" => Operator::Exch,
        "index" => Operator::Index,
        "pop" => Operator::Pop,
        "roll" => Operator::Roll,
        other => {
            return Err(FunctionError::Malformed {
                detail: format!("unknown operator {other}"),
            });
        }
    };
    Ok(Instruction::Operator(operator))
}

/// Runs a compiled type 4 program on a stack the caller supplies, already holding the inputs.
///
/// The stack is bounded and the instruction list has no backward jumps, so this always
/// terminates. A program that underflows the stack yields whatever it managed to compute
/// rather than failing: a shading with one bad colour is better than no shading.
///
/// The caller owns the stack so that a grid of a million cells allocates once rather than once
/// per cell. See [`Function::eval_into`].
///
/// Answers whether the program overflowed the stack — §7.10.5.3's "it shall be an error to
/// overflow the stack" — which this evaluator's stack, [`MAX_STACK`] deep where the clause asks
/// for at least 100, meets when a push or a `dup`, `copy`, `true` or `false` finds no room. The
/// value that did not fit is dropped and the run goes on, so the caller can record the fault.
fn evaluate_postscript(program: &[Instruction], stack: &mut Vec<Value>) -> bool {
    let mut at = 0usize;
    let mut steps = 0usize;
    let mut overflowed = false;
    // Forward-only jumps make the ceiling unreachable, and it costs one comparison to be certain
    // rather than to argue about it. Computed once rather than per instruction: the program does
    // not change length while it runs, and this loop is entered once per device pixel of a
    // shading (ADR 0339), where it was 1.6% of the whole page.
    let ceiling = program.len().saturating_mul(2).saturating_add(16);

    while let Some(instruction) = program.get(at) {
        steps = steps.saturating_add(1);
        if steps > ceiling {
            break;
        }
        at = at.saturating_add(1);

        match instruction {
            Instruction::Push(value) => {
                if stack.len() < MAX_STACK {
                    stack.push(*value);
                } else {
                    overflowed = true;
                }
            }
            Instruction::Jump(target) => at = *target,
            // §B.4 types `if` and `ifelse` as taking a `bool`, and a program that pushes a
            // number instead is the conversion [`Value`] states rather than a refusal: zero is
            // false and everything else is true. An empty stack answers `0` (see `pop`), which
            // is false, so a program that lost its condition takes the branch it would have
            // taken before this stack had types.
            Instruction::JumpUnless(target) => {
                if !stack.pop().unwrap_or(EMPTY_STACK).truth() {
                    at = *target;
                }
            }
            Instruction::Operator(operator) => {
                overflowed |= overflows(*operator, stack);
                apply_operator(*operator, stack);
            }
        }
    }
    overflowed
}

/// Whether `operator` finds no room on `stack` for what it pushes, which [`apply_operator`]
/// answers by declining (`dup`, `copy`) or the stack by growing past [`MAX_STACK`] (`true`,
/// `false`). Every other operator pops at least as many values as it pushes. One match per
/// operator, decided before the operator runs because a declined `copy` leaves no trace after.
fn overflows(operator: Operator, stack: &[Value]) -> bool {
    match operator {
        Operator::Dup => !stack.is_empty() && stack.len() >= MAX_STACK,
        Operator::True | Operator::False => stack.len() >= MAX_STACK,
        // The same window `apply_operator`'s arm declines: the count it pops, capped as it caps
        // it, over the depth below that count.
        Operator::Copy => stack.last().is_some_and(|count| {
            let count = count.integer();
            count > 0
                && stack
                    .len()
                    .saturating_sub(1)
                    .saturating_add(usize::try_from(count).unwrap_or(MAX_STACK).min(MAX_STACK))
                    > MAX_STACK
        }),
        _ => false,
    }
}

/// Applies one operator to the stack.
///
/// # Where these semantics come from, and where the standard stops
///
/// ISO 32000-2 §7.10.5.2 lists Table 42's operators and then hands their meaning to a
/// different document:
///
/// > The PostScript Language Reference, Third Edition shall define the semantics of these
/// > operators and all other syntax rules of the PostScript language. Although the semantics
/// > are those of the corresponding PostScript language operators, a full PostScript language
/// > compatible interpreter is not required.
///
/// **That deferral is normative, and this project does not hold the document deferred to.**
/// `CLAUDE.md` principle 5 forbids quoting a document one does not have as though one did, so
/// nothing below claims PLRM3's words; what it does instead is the rule that file states for a
/// clause defining nothing, applied to a clause that defines something *elsewhere*. Where the
/// deferral is the only answer available, the reading is written down **as a choice**, with
/// what it rests on, rather than presented as derived.
///
/// The standard's own summary is Annex B, which §7.10.5.3 points at:
///
/// > Annex B, "Operators in Type 4 Functions", contains a summary of these operators.
///
/// Annex B is *informative* and gives each operator one line. Where that line settles a
/// question it is quoted under §B.2 or §B.3 beside the arm it settles; where it does not, the
/// arm says so and says what was chosen instead.
///
/// Two arms exist as they do because the tolerant reading was wrong, and both were found by the
/// raster team reading this file to build a device-side evaluator —
/// `doc/QUORRA_FUNCTION_PAINT_ANSWER.md` section 6, ADR 0369. `round` is [`round_to_greater`].
/// `eq` and `ne` are §B.3's:
///
/// > Test equal
///
/// > Test not equal
///
/// which name a relation and admit no tolerance; the arms below say what the tolerance that
/// stood there actually did.
///
/// # What the audit of the rest of Table 42 turned on
///
/// Three arms are choices rather than readings, because the standard's line does not reach them
/// and the deferral cannot be quoted. Each is stated where it is made: `div`, `idiv` and `mod` by zero and `ln`, `log` and `sqrt`
/// outside their domains, where PostScript raises an error the subset has no way to express; and
/// a pop from an empty operand stack, which is [`EMPTY_STACK`].
///
/// # What a typed stack decides, and what it left alone
///
/// The stack holds [`Value`]s rather than `f32`s, which is what makes Annex B's operand and result
/// columns implementable rather than decorative: `not` is one's complement on an integer and
/// negation on a boolean, `and`, `or` and `xor` answer in the type they were given, `cvi` and `cvr`
/// are conversions rather than a truncation and a no-op, and `eq` answers §B.3's `any 1 any 2`
/// *across* the three types instead of comparing a boolean as though it were the number 1.
/// [`Value`] states the whole of what happens where an operand's type is not the one its line asks
/// for, and ADR 0371 is the argument.
///
/// What it left alone is worth as much: `and`, `or` and `xor` still agree with the arithmetic
/// they had, because over `{0, 1}` the bitwise operation is the logical one — the typing changes
/// the *type* of their answer rather than its value — and every arm that Annex B types `num`
/// answers exactly what it answered before.
///
/// # How the body is laid out
///
/// Table 42 sorts the operators into four rows, and the body is that table: each operator goes to
/// the function for its row — [`arithmetic_operator`], [`relational_boolean_or_bitwise_operator`]
/// and [`stack_operator`] — and the operators of a row are summarised in Annex B under the
/// subclause of the same name. The fourth row, `if` and `ifelse`, never reaches here:
/// [`compile_block`] turns each into a jump, which [`evaluate_postscript`] takes.
///
/// This runs once per operator of every evaluation, and a type 1 shading evaluates once per device
/// pixel (ADR 0339), so the routing is written to cost nothing: each arm names its operator again
/// rather than passing `operator` on, and the row functions are inlined into every arm, so each
/// arm compiles to its operator's own code with no second `match`. Routing the rows as three
/// or-patterns instead matched the operator twice and cost 2.70% more instructions over every type
/// 4 function of `doc/corpora-own` and `doc/pdf.js/test/pdfs` evaluated on a grid of its domain
/// under callgrind; this form costs 0.25% fewer than the single match it replaced (ADR 8613).
fn apply_operator(operator: Operator, stack: &mut Vec<Value>) {
    match operator {
        Operator::Abs => arithmetic_operator(Operator::Abs, stack),
        Operator::Add => arithmetic_operator(Operator::Add, stack),
        Operator::Atan => arithmetic_operator(Operator::Atan, stack),
        Operator::Ceiling => arithmetic_operator(Operator::Ceiling, stack),
        Operator::Cos => arithmetic_operator(Operator::Cos, stack),
        Operator::Cvi => arithmetic_operator(Operator::Cvi, stack),
        Operator::Cvr => arithmetic_operator(Operator::Cvr, stack),
        Operator::Div => arithmetic_operator(Operator::Div, stack),
        Operator::Exp => arithmetic_operator(Operator::Exp, stack),
        Operator::Floor => arithmetic_operator(Operator::Floor, stack),
        Operator::Idiv => arithmetic_operator(Operator::Idiv, stack),
        Operator::Ln => arithmetic_operator(Operator::Ln, stack),
        Operator::Log => arithmetic_operator(Operator::Log, stack),
        Operator::Mod => arithmetic_operator(Operator::Mod, stack),
        Operator::Mul => arithmetic_operator(Operator::Mul, stack),
        Operator::Neg => arithmetic_operator(Operator::Neg, stack),
        Operator::Round => arithmetic_operator(Operator::Round, stack),
        Operator::Sin => arithmetic_operator(Operator::Sin, stack),
        Operator::Sqrt => arithmetic_operator(Operator::Sqrt, stack),
        Operator::Sub => arithmetic_operator(Operator::Sub, stack),
        Operator::Truncate => arithmetic_operator(Operator::Truncate, stack),
        Operator::And => relational_boolean_or_bitwise_operator(Operator::And, stack),
        Operator::Bitshift => relational_boolean_or_bitwise_operator(Operator::Bitshift, stack),
        Operator::Eq => relational_boolean_or_bitwise_operator(Operator::Eq, stack),
        Operator::False => relational_boolean_or_bitwise_operator(Operator::False, stack),
        Operator::Ge => relational_boolean_or_bitwise_operator(Operator::Ge, stack),
        Operator::Gt => relational_boolean_or_bitwise_operator(Operator::Gt, stack),
        Operator::Le => relational_boolean_or_bitwise_operator(Operator::Le, stack),
        Operator::Lt => relational_boolean_or_bitwise_operator(Operator::Lt, stack),
        Operator::Ne => relational_boolean_or_bitwise_operator(Operator::Ne, stack),
        Operator::Not => relational_boolean_or_bitwise_operator(Operator::Not, stack),
        Operator::Or => relational_boolean_or_bitwise_operator(Operator::Or, stack),
        Operator::True => relational_boolean_or_bitwise_operator(Operator::True, stack),
        Operator::Xor => relational_boolean_or_bitwise_operator(Operator::Xor, stack),
        Operator::Copy => stack_operator(Operator::Copy, stack),
        Operator::Dup => stack_operator(Operator::Dup, stack),
        Operator::Exch => stack_operator(Operator::Exch, stack),
        Operator::Index => stack_operator(Operator::Index, stack),
        Operator::Pop => stack_operator(Operator::Pop, stack),
        Operator::Roll => stack_operator(Operator::Roll, stack),
    }
}

/// Pops one value, or [`EMPTY_STACK`] when the stack has underflowed.
fn pop(stack: &mut Vec<Value>) -> Value {
    stack.pop().unwrap_or(EMPTY_STACK)
}
/// A one-operand operator, applied where its operand already is.
///
/// A pop and a push move the stack's length twice and write it back twice for an answer that
/// lands in the slot the operand came out of; this writes it there. It is the same operator —
/// an underflow still answers from [`EMPTY_STACK`] and still leaves one value behind — and on
/// the type 4 shadings of `function_based_shading.pdf`, whose nine programs are a handful of
/// operators each, this and [`binary`] together are what keep a typed stack from costing
/// instructions against ADR 0364's measurement. ADR 0371 has the table.
fn unary(stack: &mut Vec<Value>, apply: impl Fn(Value) -> Value) {
    match stack.last_mut() {
        Some(slot) => *slot = apply(*slot),
        None => stack.push(apply(EMPTY_STACK)),
    }
}
/// A two-operand operator, applied where its *first* operand already is.
///
/// §B.2's and §B.3's two-operand lines all leave one value behind, so the second operand's
/// slot is the one that goes; see [`unary`] for why that is worth writing out.
fn binary(stack: &mut Vec<Value>, apply: impl Fn(Value, Value) -> Value) {
    let b = pop(stack);
    match stack.last_mut() {
        Some(slot) => *slot = apply(*slot, b),
        None => stack.push(apply(EMPTY_STACK, b)),
    }
}

/// Table 42's arithmetic operators, ISO 32000-2 §7.10.5.2, which §B.2 summarises one line each.
// Each arm of `apply_operator` folds this to its one operator only when it is inlined there; the
// instruction counts are in `apply_operator`'s documentation.
#[inline(always)]
fn arithmetic_operator(operator: Operator, stack: &mut Vec<Value>) {
    /// A two-operand arithmetic operator, in the type §B.2's line leaves to the operands.
    ///
    /// `add`, `sub` and `mul` are typed `num 1 num 2 … sum`, and a sum of what type is not
    /// stated. **The choice is that two integers make an integer and anything else makes a
    /// real**, on the ground that it is the only rule under which `2 3 add not` and `5 not`
    /// answer alike — a type that arithmetic threw away would make `not`, `and`, `or`, `xor`,
    /// `idiv`, `mod` and `bitshift` mean one thing on a literal and another on a value computed
    /// from two of them. An integer result that will not fit becomes a real, which keeps the
    /// magnitude approximately right where wrapping would produce a plausible wrong number.
    fn arithmetic2(
        a: Value,
        b: Value,
        integers: impl Fn(i32, i32) -> Option<i32>,
        reals: impl Fn(f32, f32) -> f32,
    ) -> Value {
        // Matched on the *pair* rather than through two `as_integer`s, because the arms are one
        // test each that way and three of the four are the arithmetic a shading spends its day
        // in: two reals, and a real meeting an integer literal — `x 4 mul` — from either side.
        // Only the last arm, where neither operand is a real, can answer an integer at all.
        // ADR 0371 has what this shape is worth against the straightforward one.
        match (a, b) {
            (Value::Real(x), Value::Real(y)) => Value::Real(reals(x, y)),
            (Value::Real(x), other) => Value::Real(reals(x, other.number())),
            (other, Value::Real(y)) => Value::Real(reals(other.number(), y)),
            (x, y) => match (x.as_integer(), y.as_integer()) {
                (Some(x), Some(y)) => integers(x, y).map_or_else(
                    || Value::Real(reals(a.number(), b.number())),
                    Value::Integer,
                ),
                _ => Value::Real(reals(a.number(), b.number())),
            },
        }
    }
    /// A one-operand arithmetic operator §B.2 types `num 1 … num 2`, which carries its type
    /// through: a value that was an integer is still one after `abs`, `floor` or `round`.
    fn arithmetic1(
        a: Value,
        integers: impl Fn(i32) -> Option<i32>,
        reals: impl Fn(f32) -> f32,
    ) -> Value {
        if let Value::Real(x) = a {
            return Value::Real(reals(x));
        }
        a.as_integer().map_or_else(
            || Value::Real(reals(a.number())),
            |x| integers(x).map_or_else(|| Value::Real(reals(a.number())), Value::Integer),
        )
    }

    match operator {
        Operator::Abs => unary(stack, |a| arithmetic1(a, i32::checked_abs, f32::abs)),
        Operator::Add => binary(stack, |a, b| {
            arithmetic2(a, b, i32::checked_add, |x, y| x + y)
        }),
        // §B.2: "Return arc tangent of num / den in degrees" — a *quotient* of two operands
        // rather than one ratio, which is why `atan2` is the right primitive and a `num / den`
        // fed to `atan` would be wrong: the quotient loses the quadrant, so `-1 -1 atan` and
        // `1 1 atan` would answer alike where the circle puts them 180° apart. The degrees run
        // over the whole circle rather than over `atan`'s half of it, so a negative answer is
        // brought up by a turn.
        Operator::Atan => binary(stack, |num, den| {
            let mut degrees = num.number().atan2(den.number()).to_degrees();
            if degrees < 0.0 {
                degrees += 360.0;
            }
            Value::Real(degrees)
        }),
        Operator::Ceiling => unary(stack, |a| arithmetic1(a, Some, f32::ceil)),
        Operator::Cos => unary(stack, |a| Value::Real(a.number().to_radians().cos())),
        // §B.2 gives these two a `num` operand and different result columns — `cvi` answers
        // `int` and `cvr` answers `real` — so they are conversions rather than arithmetic, and
        // an untyped stack could implement neither. `cvi` truncates toward zero, since it is
        // `truncate`'s arithmetic with a type change on top: `-1.5 cvi` is `-1` where `floor`
        // answers `-2`. `cvr` on an integer is the widening §7.3.3 already permits everywhere.
        Operator::Cvi => unary(stack, |a| Value::Integer(a.integer())),
        Operator::Cvr => unary(stack, |a| Value::Real(a.number())),
        // §B.2's `truncate` is typed `num 1 … num 2` rather than `num … int`, so unlike `cvi` it
        // keeps the type it was given and only removes the fraction. **The two were one arm
        // until this stack had types**, which was the honest reading of a stack that could not
        // tell them apart and is not the honest reading of one that can.
        Operator::Truncate => unary(stack, |a| arithmetic1(a, Some, f32::trunc)),
        // A quotient by zero, and below it `idiv`, `mod`, `ln`, `log` and `sqrt` outside their
        // domains. §7.10.5.2 gives these operators the semantics of the PostScript operators of
        // the same names, and Annex B's rows for them state the operation and no error; in
        // PostScript each of these is an error (`undefinedresult`, `rangecheck`). The standard
        // makes an error of two Type 4 conditions by name, a result count that differs from the
        // range and a stack overflow, and states no value for the error of these six. So `0`
        // is this program's choice and not a reading of the clause (ADR 9214). §7.10.5.1's
        // subset has no way to express an error — "Expressions involving only integers, real
        // numbers, and boolean values" is the whole of what a program may leave on the stack —
        // so the choice here is `0`, and the
        // reason it is not an infinity is that an infinity does not stay here: it becomes a
        // colour component, then a coordinate, and geometry built from one is unpredictable
        // rather than merely wrong. `/Range` would clamp it (§7.10.5.3 requires one), but the
        // value passes through the rest of the program first.
        //
        // The result is a real whatever the operands were, and §B.2 is the evidence: the `div`
        // row answers a plain `quotient` where the `idiv` row directly below it answers one
        // "as an integer", which is a distinction the annex would not draw if `div` could
        // answer an integer too.
        Operator::Div => binary(stack, |a, b| {
            let (a, b) = (a.number(), b.number());
            Value::Real(if b == 0.0 { 0.0 } else { a / b })
        }),
        // §B.2: "Raise base to exponent power", the operands in that order, answering a `real`.
        // A negative base with a fractional exponent has no real answer and `powf` says so with
        // a `NaN`, which is the one place in this table a non-number is produced deliberately:
        // unlike an infinity it cannot become a plausible coordinate, and §7.10.5.3 requires a
        // `/Range`, whose clamp maps it to a bound before any caller sees it.
        Operator::Exp => binary(stack, |a, b| Value::Real(a.number().powf(b.number()))),
        Operator::Floor => unary(stack, |a| arithmetic1(a, Some, f32::floor)),
        // §B.2: "Return int 1 divided by int 2 as an integer", and `mod` below it "Return
        // remainder after dividing int 1 by int 2" — both typed on integers in and an integer
        // out. A real operand is what §7.3.3 calls a real number present where an integer is
        // expected, so it is truncated toward zero rather than refused ([`Value`]), which is
        // also what this arm did when the stack had no types: `-7 2 idiv` is `-3` rather than
        // `floor`'s `-4`.
        Operator::Idiv => binary(stack, |a, b| {
            Value::Integer(a.integer().checked_div(b.integer()).unwrap_or(0))
        }),
        // The remainder that goes with `idiv`'s truncated quotient is the one whose sign follows
        // the *dividend*, which is what Rust's `%` computes and what a Euclidean remainder does
        // not: `-7 2 mod` is `-1` here and `1` under `rem_euclid`. The pair has to agree, since
        // `a` is `b (a b idiv) mul (a b mod) add` in either convention only when both come from
        // the same one.
        Operator::Mod => binary(stack, |a, b| {
            Value::Integer(a.integer().checked_rem(b.integer()).unwrap_or(0))
        }),
        Operator::Ln => unary(stack, |a| {
            let a = a.number();
            Value::Real(if a > 0.0 { a.ln() } else { 0.0 })
        }),
        Operator::Log => unary(stack, |a| {
            let a = a.number();
            Value::Real(if a > 0.0 { a.log10() } else { 0.0 })
        }),
        Operator::Mul => binary(stack, |a, b| {
            arithmetic2(a, b, i32::checked_mul, |x, y| x * y)
        }),
        Operator::Neg => unary(stack, |a| arithmetic1(a, i32::checked_neg, |x| -x)),
        Operator::Round => unary(stack, |a| arithmetic1(a, Some, round_to_greater)),
        Operator::Sin => unary(stack, |a| Value::Real(a.number().to_radians().sin())),
        Operator::Sqrt => unary(stack, |a| {
            let a = a.number();
            Value::Real(if a > 0.0 { a.sqrt() } else { 0.0 })
        }),
        Operator::Sub => binary(stack, |a, b| {
            arithmetic2(a, b, i32::checked_sub, |x, y| x - y)
        }),
        // The other rows' operators, which [`apply_operator`] routes to their own functions.
        _ => {}
    }
}

/// Table 42's relational, boolean and bitwise operators, ISO 32000-2 §7.10.5.2, which §B.3
/// summarises one line each.
// Each arm of `apply_operator` folds this to its one operator only when it is inlined there; the
// instruction counts are in `apply_operator`'s documentation.
#[inline(always)]
fn relational_boolean_or_bitwise_operator(operator: Operator, stack: &mut Vec<Value>) {
    /// `and`, `or` and `xor`, whose §B.3 line — `bool 1 | int 1 bool 2 | int 2 … bool 3 | int 3`
    /// — makes the result's type the operands'. Two booleans are the logical operator and
    /// anything else is the bitwise one, which is the least-loss direction of [`Value`]'s
    /// conversion policy: a boolean is exactly 1 or 0 as an integer, where an integer read as a
    /// boolean would lose every bit above the first.
    fn logic(
        a: Value,
        b: Value,
        integers: impl Fn(i32, i32) -> i32,
        booleans: impl Fn(bool, bool) -> bool,
    ) -> Value {
        match (a, b) {
            (Value::Boolean(x), Value::Boolean(y)) => Value::Boolean(booleans(x, y)),
            _ => Value::Integer(integers(a.integer(), b.integer())),
        }
    }

    match operator {
        // §B.3 types `and`, `or` and `xor` as taking `bool | int` and returning `bool | int` —
        // "Perform logical | bitwise and" — so each is two operators sharing a name, and
        // `logic` above is which one runs. **Their arithmetic did not change and could not**:
        // a boolean here used to be `1.0` or `0.0`, and over the set {0, 1} the bitwise
        // operation *is* the logical one. What changed is the type of the answer, which the
        // `not` below it can tell apart.
        Operator::And => binary(stack, |a, b| logic(a, b, |x, y| x & y, |x, y| x && y)),
        Operator::Or => binary(stack, |a, b| logic(a, b, |x, y| x | y, |x, y| x || y)),
        Operator::Xor => binary(stack, |a, b| logic(a, b, |x, y| x ^ y, |x, y| x != y)),
        // §B.3: "Perform bitwise shift of int 1 (positive is left)", which fixes the direction;
        // §7.10.5.1 gives the operators PostScript's meaning, and the PostScript Language
        // Reference, third edition, defines `bitshift` as a shift of int1's binary representation
        // in which the bits shifted out are lost and the bits shifted in are zero, in either
        // direction, warning that the result is arithmetically correct only for a positive int1.
        // So a right shift is the logical one, which holds at any width (ADR 2811, which
        // supersedes ADR 0369's and ADR 0371's sign-preserving choice). The width is this
        // evaluator's: PLRM3's Appendix B gives 32-bit two's complement as the typical limit of
        // Adobe's implementations on 32-bit machines rather than a rule for every one, and
        // [`Value`]'s `i32` is the choice, so `-8 -1 bitshift` being `2147483644` and a shift by
        // 32 bits or more leaving only zeros are answers at that width (ADR 3019).
        Operator::Bitshift => binary(stack, |value, shift| {
            let (value, shift) = (value.integer(), shift.integer());
            // The two's-complement bits of `value`, reinterpreted rather than converted.
            let bits = u32::from_ne_bytes(value.to_ne_bytes());
            let amount = shift.unsigned_abs();
            let shifted = if shift >= 0 {
                bits.checked_shl(amount)
            } else {
                bits.checked_shr(amount)
            }
            .unwrap_or(0);
            Value::Integer(i32::from_ne_bytes(shifted.to_ne_bytes()))
        }),
        // §B.3: "Perform logical | bitwise not" — two operators wearing one name, like `and`
        // above, except that here the two *disagree*. Logical `not` of true is false; the one's
        // complement of the integer `1` is `-2`, and of `63` is `-64`. Which is meant depends on
        // the operand's type, which a compiled literal carries (ADR 0371): `63 not` answers
        // `-64`, off the type §7.3.2 and §7.3.3 give the literal `63` in the file itself.
        //
        // A real reaching here is the error §7.3.3 names — a real number present where an
        // integer is expected — and [`Value`]'s policy truncates it rather than refusing, so
        // `1.5 not` is `-2`.
        Operator::Not => unary(stack, |a| match a {
            Value::Boolean(value) => Value::Boolean(!value),
            other => Value::Integer(!other.integer()),
        }),
        // §B.3 gives `eq` one line — "Test equal" — and no tolerance, and types it `any 1 any 2`
        // rather than `num 1 num 2`, so the comparison is exact (ADR 0369). A tolerance of
        // `f32::EPSILON` is not a conservative reading of the deferral but a different operator:
        // it is the gap between 1.0 and its successor, so near zero it makes millions of
        // distinct values equal — every value under 1.2e-7 equals every other, and zero — while
        // above about 8.4 million it is smaller than one unit in the last place. It is loosest
        // exactly where a type 4 program tests a boundary.
        //
        // **And `any 1 any 2` is the half this round takes.** An operator defined on every
        // object has to answer across the types rather than through them, so a boolean is never
        // equal to a number — `true 1 eq` is false — and two numbers are equal when they stand
        // for the same number whether they were written `1` or `1.0`. [`Value::equals`] is the
        // whole of it. The raster team found this in their own device-side evaluator by running
        // this tree's corpus against it and reported that ours had the same shape
        // (`doc/QUORRA_FUNCTION_PAINT_BUILT.md` section 5).
        //
        // A `NaN` operand makes `eq` false and `ne` true, which is IEEE 754's answer rather
        // than a chosen one — and unreachable through `Function::eval`, whose §7.10.5.3
        // `/Range` clamp maps a `NaN` output to a bound before any caller sees it.
        Operator::Eq => binary(stack, |a, b| Value::Boolean(a.equals(b))),
        Operator::Ne => binary(stack, |a, b| Value::Boolean(!a.equals(b))),
        // §B.3 types these four `num 1 num 2 … bool`, so unlike `eq` they do not admit a boolean
        // at all — and §7.10.5.2 makes that a requirement rather than a summary, by handing the
        // semantics to a document clause 2 lists as normative:
        //
        // > The PostScript Language Reference, Third Edition shall define the semantics of these
        // > operators and all other syntax rules of the PostScript language.
        //
        // **So a boolean does not reach these arms.** `Function::parse_postscript` refuses a
        // program in which one provably can, which is where the whole argument lives
        // ([`provable_error`]); what is left here is every program the walk could not
        // decide, and there [`Value`]'s conversion policy still stands — `true 0 gt` compares 1
        // with 0 — because an evaluator has no way to raise §7.10.5's error at a device pixel.
        // That this is a departure rather than a choice is ADR 0412's reading; the question came
        // from the raster team's ADR 0053 section 3.2 by way of
        // `doc/QUORRA_FUNCTION_PAINT_BUILT.md` section 3.
        Operator::Ge => binary(stack, |a, b| Value::Boolean(a.as_f64() >= b.as_f64())),
        Operator::Gt => binary(stack, |a, b| Value::Boolean(a.as_f64() > b.as_f64())),
        Operator::Le => binary(stack, |a, b| Value::Boolean(a.as_f64() <= b.as_f64())),
        Operator::Lt => binary(stack, |a, b| Value::Boolean(a.as_f64() < b.as_f64())),
        Operator::True => stack.push(Value::Boolean(true)),
        Operator::False => stack.push(Value::Boolean(false)),
        // The other rows' operators, which [`apply_operator`] routes to their own functions.
        _ => {}
    }
}

/// Table 42's stack operators, ISO 32000-2 §7.10.5.2, which §B.5 summarises one line each.
#[expect(
    clippy::inline_always,
    reason = "each arm of `apply_operator` folds this to its one operator only when it is inlined \
              there; the instruction counts are in `apply_operator`'s documentation"
)]
#[inline(always)]
fn stack_operator(operator: Operator, stack: &mut Vec<Value>) {
    match operator {
        Operator::Pop => {
            stack.pop();
        }
        Operator::Dup => {
            if let Some(top) = stack.last().copied()
                && stack.len() < MAX_STACK
            {
                stack.push(top);
            }
        }
        Operator::Exch => {
            let len = stack.len();
            if len >= 2 {
                stack.swap(len.saturating_sub(1), len.saturating_sub(2));
            }
        }
        // §B.5's stack operators are typed `any` throughout, so each moves a [`Value`] without
        // reading it; only the count they take is a number, and it is an `int`.
        Operator::Copy => {
            let count = pop(stack).integer();
            if count <= 0 {
                return;
            }
            let count = usize::try_from(count).unwrap_or(MAX_STACK).min(MAX_STACK);
            let start = stack.len().saturating_sub(count);
            if stack.len().saturating_add(count) > MAX_STACK {
                return;
            }
            // `extend_from_within` copies the window in place, where a `to_vec` used to
            // stand: `copy` is the one operator that allocated, and the owner's `pi.pdf`
            // reaches it once per cell. The range cannot be out of bounds, because `start`
            // came from a `saturating_sub` on this same length.
            stack.extend_from_within(start..);
        }
        Operator::Index => {
            let n = pop(stack).integer();
            if n < 0 {
                stack.push(EMPTY_STACK);
                return;
            }
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            let value = stack
                .len()
                .checked_sub(n.saturating_add(1))
                .and_then(|at| stack.get(at).copied())
                .unwrap_or(EMPTY_STACK);
            stack.push(value);
        }
        // §B.5: "Roll n elements up j times", where *up* is toward the top of the stack — which
        // is a rotation to the right of a window whose last element is the top. A negative `j`
        // rolls the other way and is not a different operation: `rem_euclid` turns it into the
        // rotation by `n - |j|` that §B.5's own `mod` in the result column describes.
        Operator::Roll => {
            let shift = pop(stack).integer();
            let count = pop(stack).integer();
            if count <= 0 {
                return;
            }
            let count = usize::try_from(count)
                .unwrap_or(usize::MAX)
                .min(stack.len());
            let start = stack.len().saturating_sub(count);
            let Some(window) = stack.get_mut(start..) else {
                return;
            };
            if count == 0 {
                return;
            }
            let count_i = i32::try_from(count).unwrap_or(1);
            let amount = shift.rem_euclid(count_i);
            let amount = usize::try_from(amount).unwrap_or(0);
            window.rotate_right(amount);
        }
        // The other rows' operators, which [`apply_operator`] routes to their own functions.
        _ => {}
    }
}

/// What a pop from an empty operand stack answers, and why it is an integer.
///
/// §7.10.5.3 makes a program that underflows malformed twice over — the inputs "shall constitute
/// the initial operand stack", and it is "an error for the number of remaining operands to differ
/// from the number of output variables specified by Range" — but §7.10.5.1's subset holds only
/// integers, reals and booleans, so there is no value that means *underflow*. Refusing the
/// program instead would refuse a document that draws: `doc/corpora-own/pi_seven_segment.pdf` is
/// hand-written, reads an empty stack in three places, and renders.
///
/// **So it is a value, and this round decided which one.** `unwrap_or(0.0)` answered a number
/// with no type, which the seven operators that can tell an integer from a boolean would each
/// have read differently the moment the stack gained types. The integer is chosen over the real
/// because §7.3.3 makes an integer usable "\[w]herever a real number is expected" while the
/// reverse is an error, so it is the one of the two that is an operand everywhere; and over the
/// boolean because a `false` here would silently satisfy `if` and `not` — the two operators that
/// decide what the *rest* of the program does — where an integer only feeds the arithmetic.
///
/// The raster team's device-side evaluator chose integer `0` too and raises a report at upload
/// (`doc/QUORRA_FUNCTION_PAINT_BUILT.md` section 3). This side does not report, and the reason is
/// not that it would be unwelcome: they can count the underflows statically because they refuse a
/// `copy`, `index` or `roll` whose count is not a constant, and this evaluator admits those, so
/// the depth is not a static quantity here. A report per evaluation would be one per device pixel
/// of a shading (ADR 0339).
const EMPTY_STACK: Value = Value::Integer(0);

/// Bounds the operand stack against a program that only pushes.
const MAX_STACK: usize = 1000;

/// `round`'s nearest integer, with a value halfway between two of them taken to the greater.
///
/// ISO 32000-2 §B.2 (informative) states the operator and, in stating it, states the whole of
/// the ambiguity:
///
/// > Round num 1 to nearest integer
///
/// A value exactly halfway between two integers is nearest to both, and neither §B.2 nor
/// §7.10.5.2 chooses between them; §7.10.5.2 defers that to a document this project does not
/// hold (see [`apply_operator`]). **So the tie is a documented choice, and the choice is the
/// greater of the two**: `-1.5` rounds to `-1`, `2.5` to `3`. Two things recommend it over the
/// alternatives rather than one. It is PostScript's own convention, which is what the deferral
/// points at even when it cannot be quoted. And it is the only one of the three candidates that
/// is a *function of the value* rather than of how the value is written down — half away from
/// zero puts a discontinuity at the origin, where `-1.5` and `1.5` round in opposite directions
/// by different rules, and a type 4 program's inputs cross zero as a matter of course
/// (§7.10.5.3's own example has a `/Domain` of `[-1.0 1.0 -1.0 1.0]`).
///
/// **This is not `f32::round`**, which rounds half away from zero, so every negative tie would go
/// the wrong way — `-6.5` to `-7` where the greater is `-6`
/// (`doc/QUORRA_FUNCTION_PAINT_ANSWER.md` section 6; ADR 0369). Their
/// observation that WGSL's `round` is half to *even* belongs beside this one, because it agrees
/// with the greater at `-6.5` and disagrees at `2.5`: a generated shader is not this function.
///
/// Written as a tie test against the floor rather than as `(value + 0.5).floor()`, which is the
/// idiom that suggests itself and is wrong: adding a half to a value whose exponent is large
/// enough rounds *before* the floor sees it, so an exactly representable integer comes back as
/// its successor.
fn round_to_greater(value: f32) -> f32 {
    let below = value.floor();
    // Exact for every finite value: where the difference could round, `below` equals `value`
    // and the difference is zero. A non-finite value falls through to `f32::round`, which
    // returns it unchanged.
    #[expect(
        clippy::float_cmp,
        reason = "a tie is an exact half and nothing else; the margin clippy suggests here is \
                  the defect this function was written to remove from `eq`"
    )]
    if value - below == 0.5 {
        below + 1.0
    } else {
        value.round()
    }
}

/// Narrows a value to the integer PostScript's integer operators are defined on.
///
/// Saturating rather than wrapping: a value outside the range is already meaningless as a
/// colour, and wrapping would turn it into a plausible-looking wrong one.
fn to_integer(value: f32) -> i32 {
    if value.is_nan() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "an `as` cast from f32 to i32 saturates at the bounds, which is intended"
    )]
    {
        value.trunc() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EvaluationFault, Function, FunctionError, Instruction, Kind, MAX_FUNCTIONS,
        MAX_STITCH_DEPTH, Operator, ProvenError, Value, compile_postscript, evaluate_postscript,
        provable_error,
    };

    /// Table 38's `/Range` is "[a]n array of 2 × n numbers": in one whose first element is no
    /// number, the two after it are not the first pair, so nothing is clipped to them.
    #[test]
    fn a_range_is_read_no_further_than_its_first_element_that_is_no_number() {
        let bytes =
            b"%PDF-1.7\n1 0 obj\n<< /FunctionType 2 /Domain [0 1] /Range [/x 0 0.5] /N 1 >>\n\
            endobj\ntrailer\n<< /Root 1 0 R >>\n";
        let document = pdf_syntax::Document::open(bytes.to_vec()).expect("the fixture opens");
        let stated = pdf_syntax::Object::Reference(pdf_syntax::ObjectId::new(1, 0));
        let function = Function::parse(&document, &stated).expect("a type 2 function");
        assert_eq!(function.eval(&[1.0]), [1.0]);
    }

    /// Compiles and runs a type 4 program, which needs no document to exist, and reads what it
    /// left behind the way §7.10.5.3 does — as numbers.
    fn calculator(source: &str, inputs: &[f32]) -> Vec<f32> {
        typed(source, inputs)
            .iter()
            .map(|value| value.number())
            .collect()
    }

    /// [`calculator`] keeping the types, for the operators whose answer is one.
    fn typed(source: &str, inputs: &[f32]) -> Vec<Value> {
        let program = compile_postscript(source.as_bytes()).expect("compiles");
        // §7.10.5.3: the inputs are the initial operand stack, and they are real numbers.
        let mut stack: Vec<Value> = inputs.iter().copied().map(Value::Real).collect();
        evaluate_postscript(&program, &mut stack);
        stack
    }

    #[test]
    fn arithmetic_follows_postscript_stack_order() {
        // The operand order matters and is easy to reverse: `a b sub` is `a - b`.
        assert_eq!(calculator("{ 7 3 sub }", &[]), vec![4.0]);
        assert_eq!(calculator("{ 8 2 div }", &[]), vec![4.0]);
        assert_eq!(calculator("{ 2 5 exp }", &[]), vec![32.0]);
        assert_eq!(calculator("{ 7 2 idiv }", &[]), vec![3.0]);
        assert_eq!(calculator("{ 7 2 mod }", &[]), vec![1.0]);
        assert_eq!(calculator("{ -3 abs }", &[]), vec![3.0]);
    }

    /// Division by zero must yield a number rather than an infinity.
    ///
    /// The value `0` is a choice and not a derivation. ISO 32000-2 §7.10.5.2 gives `div`,
    /// `idiv`, `mod`, `ln`, `log` and `sqrt` the semantics of their PostScript namesakes, where
    /// each of these operands is an error, and Annex B (B.2) lists the operations without any
    /// error or value for one. The standard states no result for such an error, so every
    /// expected `0` below is the program's documented choice (ADR 9214).
    ///
    /// A `NaN` or infinity here does not stay here: it becomes a colour component, then a
    /// coordinate, and geometry built from it is unpredictable rather than merely wrong.
    #[test]
    fn division_by_zero_yields_a_finite_value() {
        assert_eq!(calculator("{ 1 0 div }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 1 0 idiv }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 1 0 mod }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 0 ln }", &[]), vec![0.0]);
        assert_eq!(calculator("{ -1 sqrt }", &[]), vec![0.0]);
        for value in calculator("{ 0 log }", &[]) {
            assert!(value.is_finite());
        }
    }

    #[test]
    fn conditionals_take_the_branch_the_test_selects() {
        assert_eq!(calculator("{ 1 { 10 } { 20 } ifelse }", &[]), vec![10.0]);
        assert_eq!(calculator("{ 0 { 10 } { 20 } ifelse }", &[]), vec![20.0]);
        // A bare `if` leaves the stack untouched when the test is false.
        assert_eq!(calculator("{ 5 0 { 99 } if }", &[]), vec![5.0]);
        assert_eq!(calculator("{ 5 1 { 99 } if }", &[]), vec![5.0, 99.0]);
        // Nested, because the jump targets are computed and easy to get wrong.
        assert_eq!(
            calculator("{ 1 { 0 { 1 } { 2 } ifelse } { 3 } ifelse }", &[]),
            vec![2.0]
        );
    }

    #[test]
    fn stack_operators_move_what_they_say() {
        assert_eq!(calculator("{ 1 2 exch }", &[]), vec![2.0, 1.0]);
        assert_eq!(calculator("{ 1 2 dup }", &[]), vec![1.0, 2.0, 2.0]);
        assert_eq!(calculator("{ 1 2 3 pop }", &[]), vec![1.0, 2.0]);
        // `index` counts from the top, with 0 being the top itself.
        assert_eq!(
            calculator("{ 7 8 9 2 index }", &[]),
            vec![7.0, 8.0, 9.0, 7.0]
        );
        assert_eq!(calculator("{ 1 2 2 copy }", &[]), vec![1.0, 2.0, 1.0, 2.0]);
        // `roll` rotates the top n elements upward by j.
        assert_eq!(calculator("{ 1 2 3 3 1 roll }", &[]), vec![3.0, 1.0, 2.0]);
        assert_eq!(calculator("{ 1 2 3 3 -1 roll }", &[]), vec![2.0, 3.0, 1.0]);
        // §B.5 takes j modulo n, so a roll further than the window is the same roll.
        assert_eq!(calculator("{ 1 2 3 3 4 roll }", &[]), vec![3.0, 1.0, 2.0]);
        assert_eq!(calculator("{ 1 2 3 3 0 roll }", &[]), vec![1.0, 2.0, 3.0]);
        // `copy` of nothing is nothing, which is the boundary the count is guarded at.
        assert_eq!(calculator("{ 1 2 0 copy }", &[]), vec![1.0, 2.0]);
    }

    /// §B.2's four ways of removing a fraction, side by side, on a negative tie.
    ///
    /// The four disagree only there, which is why one of them was wrong for the tree's whole
    /// life and no test saw it. `round`'s tie goes to the greater of the two integers
    /// ([`super::round_to_greater`]); `floor` goes down, `ceiling` up, and `truncate` and `cvi`
    /// toward zero.
    #[test]
    fn the_four_operators_that_drop_a_fraction_disagree_only_on_a_tie() {
        assert_eq!(calculator("{ -1.5 floor }", &[]), vec![-2.0]);
        assert_eq!(calculator("{ -1.5 ceiling }", &[]), vec![-1.0]);
        assert_eq!(calculator("{ -1.5 truncate }", &[]), vec![-1.0]);
        assert_eq!(calculator("{ -1.5 cvi }", &[]), vec![-1.0]);
        assert_eq!(calculator("{ -1.5 round }", &[]), vec![-1.0]);
        // Away from a tie all five agree with arithmetic and with each other where they can.
        assert_eq!(calculator("{ -1.4 round }", &[]), vec![-1.0]);
        assert_eq!(calculator("{ -1.6 round }", &[]), vec![-2.0]);
    }

    /// `round`'s tie goes to the greater integer, in both half-planes and at zero.
    ///
    /// `f32::round` is half away from zero, so under it every value in the first row answers one
    /// lower. ADR 0369, and `doc/QUORRA_FUNCTION_PAINT_ANSWER.md` section 6.
    #[test]
    fn round_takes_a_tie_to_the_greater_integer() {
        assert_eq!(calculator("{ -6.5 round }", &[]), vec![-6.0]);
        assert_eq!(calculator("{ -1.5 round }", &[]), vec![-1.0]);
        assert_eq!(calculator("{ -0.5 round }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 0.5 round }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 1.5 round }", &[]), vec![2.0]);
        // Half to even — which is what a WGSL `round` does, and therefore what a device-side
        // evaluator of the same program would answer — agrees at -6.5 and parts here.
        assert_eq!(calculator("{ 2.5 round }", &[]), vec![3.0]);
        // A value large enough that no half exists between two of its neighbours comes back
        // unchanged. `(value + 0.5).floor()` answers 8388610 for the second of these.
        assert_eq!(calculator("{ 8388608 round }", &[]), vec![8_388_608.0]);
        assert_eq!(calculator("{ 8388609 round }", &[]), vec![8_388_609.0]);
    }

    /// §B.3's `eq` is a relation, not a proximity: it holds for equal values and nothing else.
    ///
    /// The first two of these measure an `f32::EPSILON` tolerance (ADR 0369) — it would make every
    /// value under 1.2e-7 equal to zero and to every other, which is where a type 4 program tests
    /// a boundary.
    #[test]
    fn equality_is_exact_rather_than_approximate() {
        assert_eq!(calculator("{ 0 1e-8 eq }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 0 1e-8 ne }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 0.1 0.1 eq }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 1 1.0 eq }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 1 2 eq }", &[]), vec![0.0]);
        // Each is the other's complement for every pair, which the tolerant pair also was and
        // which is worth pinning: two thresholds are two chances to disagree.
        for operands in ["0 1e-8", "3 3", "-1 1", "1e-30 -1e-30", "1e20 1e20"] {
            let equal = calculator(&format!("{{ {operands} eq }}"), &[]);
            let not_equal = calculator(&format!("{{ {operands} ne }}"), &[]);
            assert_eq!(
                equal.first().copied().map(|value| 1.0 - value),
                not_equal.first().copied(),
                "eq and ne disagree on {operands}"
            );
        }
    }

    /// §B.2's `atan` answers over the whole circle, and takes its quadrant from two operands.
    ///
    /// A `num den atan` implemented as the arc tangent of one quotient loses the quadrant, so
    /// the second and fourth of these would answer 45 and 225 the wrong way round.
    #[test]
    fn atan_answers_in_degrees_over_the_whole_circle() {
        assert_eq!(calculator("{ 0 1 atan }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 1 0 atan }", &[]), vec![90.0]);
        assert_eq!(calculator("{ 0 -1 atan }", &[]), vec![180.0]);
        assert_eq!(calculator("{ -1 0 atan }", &[]), vec![270.0]);
        assert_eq!(calculator("{ 1 1 atan }", &[]), vec![45.0]);
        assert_eq!(calculator("{ -1 -1 atan }", &[]), vec![225.0]);
        // Nothing leaves the circle, over a sweep of both operands including the origin, which
        // has no arc tangent and must still answer a number.
        for num in -8_i32..=8 {
            for den in -8_i32..=8 {
                let out = calculator(&format!("{{ {num} {den} atan }}"), &[]);
                let angle = out.first().copied().expect("one value");
                assert!(
                    (0.0..=360.0).contains(&angle),
                    "{num} {den} atan left the circle at {angle}"
                );
            }
        }
    }

    /// §B.2's `idiv` and `mod` are the truncating pair, so a remainder follows its dividend.
    #[test]
    fn integer_division_truncates_toward_zero_and_its_remainder_follows_the_dividend() {
        assert_eq!(calculator("{ -7 2 idiv }", &[]), vec![-3.0]);
        assert_eq!(calculator("{ 7 -2 idiv }", &[]), vec![-3.0]);
        assert_eq!(calculator("{ -7 2 mod }", &[]), vec![-1.0]);
        assert_eq!(calculator("{ 7 -2 mod }", &[]), vec![1.0]);
        // The pair has to reconstruct the dividend, which is what makes it a pair.
        assert_eq!(
            calculator("{ -7 2 idiv 2 mul -7 2 mod add }", &[]),
            vec![-7.0]
        );
    }

    /// §B.3's `and`, `or` and `xor` agree in *arithmetic* whichever operator was meant.
    ///
    /// The clause types them `bool | int` in and `bool | int` out, so each is two operators
    /// sharing a name — and over `{0, 1}` the bitwise operation computes what the logical one
    /// computes, which is why this arm was right before the stack had types and is still right
    /// now. What the types changed is which *type* comes back, and
    /// [`the_bitwise_and_logical_operators_differ_in_the_type_of_their_answer`] is where that
    /// shows.
    #[test]
    fn the_boolean_and_bitwise_operators_are_the_same_operator_on_zero_and_one() {
        assert_eq!(calculator("{ true true and }", &[]), vec![1.0]);
        assert_eq!(calculator("{ true false and }", &[]), vec![0.0]);
        assert_eq!(calculator("{ true false or }", &[]), vec![1.0]);
        assert_eq!(calculator("{ false false or }", &[]), vec![0.0]);
        assert_eq!(calculator("{ true true xor }", &[]), vec![0.0]);
        assert_eq!(calculator("{ true false xor }", &[]), vec![1.0]);
        // The same three arms on integers, where the answer is the bit pattern's.
        assert_eq!(calculator("{ 6 3 and }", &[]), vec![2.0]);
        assert_eq!(calculator("{ 6 3 or }", &[]), vec![7.0]);
        assert_eq!(calculator("{ 6 3 xor }", &[]), vec![5.0]);
    }

    /// `not` is whichever of §B.3's two operators the operand's type selects.
    ///
    /// The clause makes `not` two operators sharing a name — `bool 1 | int 1 … bool 2 | int 2` —
    /// and unlike `and`, `or` and `xor` the two disagree on `{0, 1}`: the one's complement of the
    /// integer `1` is `-2` and of `63` is `-64`, where the logical operator answers false and
    /// false. `63 not` is `-64`, and nothing has to be inferred to get there: §7.3.2 and §7.3.3
    /// give the token `63` its type in the file itself (ADR 0371).
    ///
    /// A real reaching `not` is §7.3.3's error — a real where an integer is expected — and
    /// [`Value`]'s policy truncates rather than refusing, which is the last line.
    #[test]
    fn not_is_the_operator_its_operands_type_selects() {
        assert_eq!(typed("{ true not }", &[]), vec![Value::Boolean(false)]);
        assert_eq!(typed("{ false not }", &[]), vec![Value::Boolean(true)]);
        assert_eq!(typed("{ 63 not }", &[]), vec![Value::Integer(-64)]);
        assert_eq!(typed("{ 1 not }", &[]), vec![Value::Integer(-2)]);
        assert_eq!(typed("{ 0 not }", &[]), vec![Value::Integer(-1)]);
        assert_eq!(typed("{ 1.5 not }", &[]), vec![Value::Integer(-2)]);
    }

    /// §B.3 types `eq` and `ne` `any 1 any 2`, so a boolean is an operand and is never a number.
    ///
    /// **This is the defect the typed stack was built for**, and the first line is the whole of
    /// it: with a boolean stored as `1.0`, `true 1 eq` answered *true*. The raster team found it
    /// in their own device-side evaluator by running this tree's corpus against it and reported
    /// that ours had the same shape (`doc/QUORRA_FUNCTION_PAINT_BUILT.md` section 5).
    ///
    /// The other half of `any 1 any 2` is that two *numbers* are equal when they stand for the
    /// same number, whichever type each was written in — §7.3.3 says an integer may be used
    /// wherever a real is expected, so `1` and `1.0` are one number written two ways.
    #[test]
    fn a_boolean_is_never_equal_to_a_number_and_a_number_never_to_a_boolean() {
        assert_eq!(calculator("{ true 1 eq }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 1 true eq }", &[]), vec![0.0]);
        assert_eq!(calculator("{ true 1 ne }", &[]), vec![1.0]);
        assert_eq!(calculator("{ false 0 eq }", &[]), vec![0.0]);
        assert_eq!(calculator("{ false 0 ne }", &[]), vec![1.0]);
        // Two booleans compare as booleans, which is the operator's other half.
        assert_eq!(calculator("{ true true eq }", &[]), vec![1.0]);
        assert_eq!(calculator("{ true false eq }", &[]), vec![0.0]);
        // And two numbers compare by value across their own two types.
        assert_eq!(calculator("{ 1 1.0 eq }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 0 0.0 eq }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 2 1.0 eq }", &[]), vec![0.0]);
    }

    /// The bitwise and logical operators answer in the type of what they were given.
    ///
    /// §B.3's result column is `bool 3 | int 3` and the operands decide which. The arithmetic is
    /// the same either way over `{0, 1}` — that is the test above — so the difference is only
    /// visible through an operator that reads the type, and `not` is the one that does.
    #[test]
    fn the_bitwise_and_logical_operators_differ_in_the_type_of_their_answer() {
        assert_eq!(typed("{ true true and }", &[]), vec![Value::Boolean(true)]);
        assert_eq!(typed("{ 1 1 and }", &[]), vec![Value::Integer(1)]);
        // Which is what the next operator sees: false against the one's complement of 1.
        assert_eq!(calculator("{ true true and not }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 1 1 and not }", &[]), vec![-2.0]);
        // A boolean meeting an integer is the error §7.3.3 names, and [`Value`]'s policy reads
        // the boolean as the 1 or 0 it stands for rather than the integer as a truth value.
        assert_eq!(typed("{ true 6 and }", &[]), vec![Value::Integer(0)]);
        assert_eq!(typed("{ true 6 or }", &[]), vec![Value::Integer(7)]);
    }

    /// Arithmetic carries its operands' type, and above 2²⁴ that is the difference between an
    /// exact answer and a rounded one.
    ///
    /// §B.2 types `add` as `num 1 num 2 … sum` and does not say what a sum is. Two integers make
    /// an integer here, which is what keeps `not` and the bitwise operators meaning one thing on
    /// a literal and the same thing on a value computed from two — and, as a second consequence
    /// nobody chose it for, it is exact where `f32` is not: `16777216` is the last integer with
    /// no `f32` neighbour below it, so the second line is the arithmetic this evaluator did
    /// before it had types.
    #[test]
    fn integer_arithmetic_stays_integer_and_is_exact_where_a_float_is_not() {
        assert_eq!(typed("{ 2 3 add }", &[]), vec![Value::Integer(5)]);
        assert_eq!(typed("{ 2 3.0 add }", &[]), vec![Value::Real(5.0)]);
        assert_eq!(
            calculator("{ 16777216 1 add 1 add }", &[]),
            vec![16_777_218.0]
        );
        assert_eq!(
            calculator("{ 16777216.0 1 add 1 add }", &[]),
            vec![16_777_216.0]
        );
        // §B.2 gives `div` a plain quotient where `idiv` directly below it answers one "as an
        // integer", so a quotient is a real even when it divides exactly.
        assert_eq!(typed("{ 6 3 div }", &[]), vec![Value::Real(2.0)]);
        assert_eq!(typed("{ 6 3 idiv }", &[]), vec![Value::Integer(2)]);
        // `truncate` keeps its operand's type (`num 1 … num 2`) where `cvi` converts
        // (`num … int`), which is the pair Annex B distinguishes and an untyped stack could not.
        assert_eq!(typed("{ 1.5 truncate }", &[]), vec![Value::Real(1.0)]);
        assert_eq!(typed("{ 1.5 cvi }", &[]), vec![Value::Integer(1)]);
        assert_eq!(typed("{ 1 cvr }", &[]), vec![Value::Real(1.0)]);
    }

    /// The four ordering operators still read a boolean as 1 or 0 where nothing proved they would.
    ///
    /// §B.3 types them `num 1 num 2`, so unlike `eq` they do not admit a boolean at all and
    /// PostScript refuses one — and §7.10.5.2's normative deferral makes that a requirement of
    /// ISO 32000-2 rather than a summary of another language. **A function whose program
    /// provably does it is refused before it is ever evaluated** (ADR 0412), which is what
    /// `a_program_whose_comparison_provably_reads_a_boolean_is_refused` pins.
    ///
    /// What this one pins is the arm underneath that refusal: for every program the compile-time
    /// walk could not decide, the evaluator still has to answer at a device pixel, and there
    /// [`Value`]'s conversion policy stands. It is also the contract answer raster asked for in
    /// `doc/QUORRA_FUNCTION_PAINT_BUILT.md` section 3, pinned so that the two evaluators cannot
    /// drift apart on it.
    #[test]
    fn an_ordering_operator_reads_a_boolean_as_a_number_rather_than_refusing_it() {
        assert_eq!(calculator("{ true 0 gt }", &[]), vec![1.0]);
        assert_eq!(calculator("{ false 1 lt }", &[]), vec![1.0]);
        assert_eq!(calculator("{ true true ge }", &[]), vec![1.0]);
        assert_eq!(calculator("{ false true le }", &[]), vec![1.0]);
        // The conforming operands are untouched by any of it.
        assert_eq!(calculator("{ 2 1 gt }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 1 2 gt }", &[]), vec![0.0]);
    }

    /// Whether [`provable_error`] proves it of a program with `inputs` inputs.
    fn reaches(source: &str, inputs: usize) -> bool {
        let program = compile_postscript(source.as_bytes()).expect("compiles");
        provable_error(&program, inputs, None) == Some(ProvenError::OrderingOnBoolean)
    }

    /// A program that provably compares a boolean is refused, and the walk says why.
    ///
    /// §7.10.5.2 hands the four operators' semantics to a document clause 2 makes normative, and
    /// §B.3 corroborates with `num 1 num 2` — three operand classes in one table, `any 1 any 2`
    /// for `eq` and `bool | int` for `and`. So the operand is not one, and
    /// [`provable_error`] has the argument for refusing rather than converting.
    ///
    /// Each line is a different route a boolean takes to the operand: a literal, an `eq`, a
    /// comparison of its own, `and` on two booleans, `not` on one, and one arriving through the
    /// stack operators rather than in place.
    #[test]
    fn a_program_whose_comparison_provably_reads_a_boolean_is_refused() {
        assert!(reaches("{ true 0 gt }", 0));
        assert!(reaches("{ 0 false ge }", 0));
        assert!(reaches("{ 1 1 eq 0 lt }", 0));
        assert!(reaches("{ 1 2 gt 0 le }", 0));
        assert!(reaches("{ true true and 0 gt }", 0));
        assert!(reaches("{ true not 0 gt }", 0));
        assert!(reaches("{ 0 true exch gt }", 0));
        assert!(reaches("{ true dup pop 0 gt }", 0));
        assert!(reaches("{ true 0 2 1 roll gt }", 0));
        // An input is a real (§7.10.5.3), so a comparison against one is not this.
        assert!(reaches("{ true lt }", 1));
    }

    /// Every conforming shape a type 4 program takes stays admitted.
    ///
    /// The walk under-approximates on purpose: what it cannot prove it admits, so the cost of it
    /// being wrong is a departure left where it was rather than a document refused. These are the
    /// shapes the corpus's own type 4 functions are made of — a coordinate against a literal, a
    /// pair of comparisons joined by `and`, a comparison inside a branch, and one whose operand
    /// arrives through `index` or `copy`.
    #[test]
    fn a_conforming_program_is_not_refused() {
        assert!(!reaches("{ 0.5 gt }", 1));
        assert!(!reaches("{ dup 0.1 ge exch 0.2 le and }", 1));
        assert!(!reaches("{ 2 copy gt exch pop exch pop }", 2));
        assert!(!reaches("{ 1 index 0.5 lt { 0 } { 1 } ifelse }", 2));
        assert!(!reaches("{ dup 0.5 gt { 1 sub } if 0.25 lt }", 1));
        assert!(!reaches("{ 4 mul cvi 2 mod 0 eq }", 1));
        // `eq` and `ne` are §B.3's `any 1 any 2` and admit a boolean by the clause's own word.
        assert!(!reaches("{ true false eq }", 0));
        assert!(!reaches("{ 1 2 gt true eq }", 0));
    }

    /// The walk declines to prove anything about a join, which is where it errs on purpose.
    ///
    /// Both arms of an `ifelse` leave a boolean, so a *merging* analysis would prove the `gt`
    /// below reads one. This one forgets the stack at a join instead — [`fold_constants`]'
    /// discipline — so the program is admitted and the evaluator's conversion answers it. The
    /// test is here so that the imprecision is a decision on the record rather than a surprise.
    #[test]
    fn a_boolean_that_survives_a_join_is_not_proven() {
        assert!(!reaches("{ 0.5 gt { true } { false } ifelse 0 gt }", 1));
    }

    /// A refused program leaves through [`FunctionError`], which every caller already reports.
    #[test]
    fn a_refused_program_is_a_function_error_rather_than_a_value() {
        let source = b"%PDF-1.7\n1 0 obj\n<< /FunctionType 4 /Domain [0 1] /Range [0 1] \
                       /Length 15 >>\nstream\n{ true 0 gt }\nendstream\nendobj\n\
                       trailer\n<< /Root 1 0 R >>\n"
            .to_vec();
        let document = pdf_syntax::Document::open(source).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        let error = Function::parse(&document, &object).expect_err("refused");
        assert!(
            matches!(&error, FunctionError::Malformed { detail } if detail.contains("boolean")),
            "{error:?}"
        );
    }

    /// A type 4 function over `/Domain [0 1]` with `range` as its `/Range`, built through
    /// [`Function::parse`] so that the refusals are the ones a document meets.
    fn type4(program: &str, range: &str) -> Result<Function, FunctionError> {
        let source = format!(
            "%PDF-1.7\n1 0 obj\n<< /FunctionType 4 /Domain [0 1] /Range {range} /Length {} >>\n\
             stream\n{program}\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n",
            program.len().saturating_add(1)
        );
        let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        Function::parse(&document, &object)
    }

    /// §7.10.5.3's three errors, refused at parse time where every run commits them: "It shall be
    /// an error for the number of remaining operands to differ from the number of output variables
    /// specified by Range or for any of them to be objects other than numbers", and "it shall be an
    /// error to overflow the stack".
    #[test]
    fn a_program_that_errs_on_every_run_is_refused() {
        let refused = |program: &str, why: &str| {
            let error = type4(program, "[0 1]").expect_err(program);
            assert!(
                matches!(&error, FunctionError::Malformed { detail } if detail.contains(why)),
                "{program}: {error:?}"
            );
        };
        // One input on the stack, one output declared.
        refused("{ 1 }", "different number");
        refused("{ pop }", "different number");
        refused("{ 0.5 gt }", "boolean as an output");
        refused(
            &format!("{{ {} }}", "1 ".repeat(super::MAX_STACK)),
            "overflows",
        );
        refused(
            &format!("{{ {} true }}", "1 ".repeat(super::MAX_STACK - 1)),
            "overflows",
        );
        refused("{ 0.5 gt { 1 1 } { 2 2 } ifelse }", "different number");
        // The same shapes, conforming, are admitted.
        for program in [
            "{ 2 mul }",
            "{ 0.5 gt { 1 } { 0 } ifelse }",
            "{ dup 0.5 gt { pop 1 } if }",
        ] {
            assert!(type4(program, "[0 1]").is_ok(), "{program}");
        }
        assert!(type4("{ dup }", "[0 1 0 1]").is_ok());
    }

    /// The same errors where only some inputs commit them: the evaluator answers within the range
    /// and records the fault on the function, so a caller with a report can tell the answer from
    /// one the program produced.
    #[test]
    fn an_error_that_depends_on_the_input_is_recorded_as_a_fault() {
        let faults_at = |program: &str, input: f32| {
            let function = type4(program, "[0 1]").expect(program);
            let out = function.eval(&[input]);
            assert_eq!(out.len(), 1, "{program} at {input}");
            function.evaluation_fault()
        };
        let counts = "{ 0.5 gt { 1 1 } { 1 } ifelse }";
        assert_eq!(faults_at(counts, 0.1), None);
        assert_eq!(faults_at(counts, 0.9), Some(EvaluationFault::OutputCount));
        // The second arm runs to the end of the program, so the join is after its last
        // instruction; a walk that missed it would read the boolean as every run's output.
        let boolean = "{ 0.5 gt { 1 } { true } ifelse }";
        assert_eq!(faults_at(boolean, 0.9), None);
        assert_eq!(
            faults_at(boolean, 0.1),
            Some(EvaluationFault::NonNumberOutput)
        );
        let deep = format!(
            "{{ 0.5 gt {{ {} {} }} {{ 1 }} ifelse }}",
            "1 ".repeat(super::MAX_STACK + 1),
            "pop ".repeat(super::MAX_STACK - 1)
        );
        assert_eq!(faults_at(&deep, 0.1), None);
        assert_eq!(faults_at(&deep, 0.9), Some(EvaluationFault::StackOverflow));
    }

    /// ISO 32000-2 §7.10.5.3's three errors, where some input commits one, keep a §8.7.4.5.2
    /// type 1 shading's program off the device, which records none of them; a program whose
    /// every path ends in `/Range`'s count of numbers is handed over, an arm that leaves an
    /// integer joining one that leaves a real included (ADR 2940).
    #[test]
    fn a_program_some_input_makes_fault_is_not_handed_to_a_device() {
        let shading = |program: &str| {
            let source = format!(
                "%PDF-1.7\n1 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1] \
                 /Length {} >>\nstream\n{program}\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n",
                program.len().saturating_add(1)
            );
            let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
            let object = document.get(pdf_syntax::ObjectId {
                number: 1,
                generation: 0,
            });
            Function::parse(&document, &object).expect(program)
        };
        let unit = [0.0, 1.0, 0.0, 1.0];
        let deep = format!(
            "{{ pop 0.5 gt {{ {} {} }} {{ 1 }} ifelse }}",
            "1 ".repeat(super::MAX_STACK + 1),
            "pop ".repeat(super::MAX_STACK - 1)
        );
        for (program, fault) in [
            (
                "{ pop 0.5 gt { 1 1 } { 1 } ifelse }",
                EvaluationFault::OutputCount,
            ),
            ("{ pop 0.5 gt { 1 } if }", EvaluationFault::OutputCount),
            (
                "{ pop 0.5 gt { 1 } { true } ifelse }",
                EvaluationFault::NonNumberOutput,
            ),
            (deep.as_str(), EvaluationFault::StackOverflow),
        ] {
            let function = shading(program);
            assert!(function.may_fault(), "{program}");
            assert!(function.device_program(unit).is_none(), "{program}");
            // The processor's grid, which draws it instead, asks every cell and says the fault.
            for x in [0.1, 0.9] {
                let _ = function.eval(&[x, 0.5]);
            }
            assert_eq!(function.evaluation_fault(), Some(fault), "{program}");
        }
        // A count the walk cannot read is a program it cannot decide, and is drawn by the
        // processor too, whether or not some input faults.
        assert!(shading("{ pop cvi index }").device_program(unit).is_none());

        for program in [
            "{ add 2 div }",
            "{ pop 0.5 gt { 0 } { 0.5 } ifelse }",
            "{ 0.5 gt { pop 1 } { 2 mul } ifelse }",
            "{ pop 0.5 gt { 1 } { 0 } ifelse dup 0.5 lt { 2 } { 3 } ifelse add }",
        ] {
            let function = shading(program);
            assert!(!function.may_fault(), "{program}");
            assert!(function.device_program(unit).is_some(), "{program}");
        }
    }

    /// A clone is the same function of the file, so a fault one clone meets is the other's: the
    /// instance a caller asks after drawing need not be the one that evaluated (ISO 32000-2
    /// §7.10.5.3's count error, met only above 0.5; ADR 2848).
    #[test]
    fn a_fault_a_clone_meets_is_the_functions() {
        let function = type4("{ 0.5 gt { 1 1 } { 1 } ifelse }", "[0 1]").expect("parses");
        let clone = function.clone();
        let _ = clone.eval(&[0.9]);
        assert_eq!(
            function.evaluation_fault(),
            Some(EvaluationFault::OutputCount)
        );
    }

    /// A scope sees every type 4 function parsed inside it, still reads a cell after the scope
    /// closed (the type 1 grid is evaluated after interpretation returns), hands its functions
    /// to the scope around it, and keeps the bits of a function already dropped. The errors are
    /// §7.10.5.3's, each met for some inputs only.
    #[test]
    fn a_watch_sees_what_its_span_parsed_and_what_was_evaluated_later() {
        let counts = "{ 0.5 gt { 1 1 } { 1 } ifelse }";
        let boolean = "{ 0.5 gt { 1 } { true } ifelse }";
        let ((kept, inner), outer) = super::watching(|| {
            super::watching(|| {
                let kept = type4(counts, "[0 1]").expect("parses");
                // Parsed, evaluated where it errs, and dropped inside the span.
                let _ = type4(boolean, "[0 1]").expect("parses").eval(&[0.1]);
                // A function of another type is never watched: it cannot meet these errors.
                assert!(type4_free_function().is_ok());
                kept
            })
        });
        assert_eq!(inner.len(), 2, "both type 4 functions, and nothing else");
        assert_eq!(
            outer.len(),
            2,
            "the inner scope's functions are the outer's too"
        );
        assert_eq!(inner.faults(), [EvaluationFault::NonNumberOutput]);
        let _ = kept.eval(&[0.1]);
        assert_eq!(inner.faults(), [EvaluationFault::NonNumberOutput]);
        let _ = kept.eval(&[0.9]);
        assert_eq!(
            outer.faults(),
            [
                EvaluationFault::OutputCount,
                EvaluationFault::NonNumberOutput
            ]
        );
        // A scope that parses nothing watches nothing.
        let ((), empty) = super::watching(|| ());
        assert!(empty.is_empty() && empty.faults().is_empty());
    }

    /// A scope that parses more functions than it keeps alive folds the dropped ones into its
    /// settled bits rather than holding a cell per parse, and loses no fault doing it.
    #[test]
    fn a_watch_holds_the_live_functions_and_the_dropped_ones_bits() {
        let boolean = "{ 0.5 gt { 1 } { true } ifelse }";
        let ((), watched) = super::watching(|| {
            let _ = type4(boolean, "[0 1]").expect("parses").eval(&[0.1]);
            for _ in 0..1000 {
                drop(type4("{ 2 mul }", "[0 1]").expect("parses"));
            }
        });
        assert!(watched.len() < 64, "{} cells kept", watched.len());
        assert_eq!(watched.faults(), [EvaluationFault::NonNumberOutput]);
    }

    /// ISO 32000-2 §7.10.3, Table 40: `/N` is required and has no default, so a type 2 function
    /// stating none, or a name in its place, is refused and says which entry; the same function
    /// with `/N 1` parses.
    #[test]
    fn a_type_2_function_without_its_required_exponent_is_refused_by_name() {
        let parse = |entries: &str| {
            let source = format!(
                "%PDF-1.7\n1 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] {entries} >>\n\
                 endobj\ntrailer\n<< /Root 1 0 R >>\n"
            );
            let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
            let object = document.get(pdf_syntax::ObjectId {
                number: 1,
                generation: 0,
            });
            Function::parse(&document, &object)
        };
        for entries in ["", "/N /One"] {
            match parse(entries) {
                Err(FunctionError::Malformed { detail }) => {
                    assert!(detail.contains("/N"), "{entries:?}: {detail}");
                }
                other => panic!("{entries:?} was not refused: {other:?}"),
            }
        }
        assert!(parse("/N 1").is_ok());
    }

    /// A type 2 function, which §7.10.5.3's errors cannot reach.
    fn type4_free_function() -> Result<Function, FunctionError> {
        let document = pdf_syntax::Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>\n\
              endobj\ntrailer\n<< /Root 1 0 R >>\n"
                .to_vec(),
        )
        .expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        Function::parse(&document, &object)
    }

    /// **`inf` and `NaN` are `f32::from_str`'s spellings and belong to neither §7.3.3 nor Table
    /// 42, so a program stating one is malformed.**
    ///
    /// §7.10.5.2 sends the operand syntax to §7.3.3 — "[t]he operand syntax for Type 4 functions
    /// shall follow PDF conventions rather than PostScript language conventions" — and both of
    /// §7.3.3's forms are one or more decimal digits. Table 42 lists the operators, and none of
    /// them is called `inf`, `infinity` or `NaN`. A token that is neither is therefore a refusal,
    /// where a pushed infinity would leave through the arithmetic as a `NaN` in a colour
    /// component (ADR 0733).
    #[test]
    fn a_token_spelling_infinity_is_no_more_a_number_than_an_operator() {
        for source in ["{ inf }", "{ infinity }", "{ -inf }", "{ NaN }", "{ nan }"] {
            let error = compile_postscript(source.as_bytes()).expect_err(source);
            assert!(
                matches!(&error, FunctionError::Malformed { .. }),
                "{source}: {error:?}"
            );
        }
        // A magnitude past `f32` is a different question and keeps the clause's own answer: the
        // range "may be limited by the internal representations used in the computer", so it is
        // bounded rather than refused or turned into an infinity.
        assert_eq!(
            typed("{ 1e40 }", &[]),
            vec![Value::Real(f32::MAX)],
            "a value beyond the representation is the representation's limit"
        );
        // And the exponent itself is still read, which is this function's older choice.
        assert_eq!(typed("{ 1e-8 }", &[]), vec![Value::Real(1e-8)]);
    }

    /// A pop from an empty operand stack is the integer zero, and `not` is what says so.
    ///
    /// [`EMPTY_STACK`] has the argument. The observable half is that it is not a *boolean*:
    /// a `false` there would answer `true` under `not` and would silently satisfy `if`.
    #[test]
    fn an_empty_operand_stack_reads_as_the_integer_zero() {
        assert_eq!(typed("{ not }", &[]), vec![Value::Integer(-1)]);
        assert_eq!(typed("{ add }", &[]), vec![Value::Integer(0)]);
        assert_eq!(typed("{ 5 index }", &[]), vec![Value::Integer(0)]);
        // Zero is false, so a program that lost its condition takes the else branch.
        assert_eq!(calculator("{ { 10 } { 20 } ifelse }", &[]), vec![20.0]);
    }

    /// §B.4's condition is a `bool`, and a number in its place is read rather than refused.
    ///
    /// The conforming form is the first two lines. The rest is [`Value`]'s conversion policy in
    /// the one direction §7.3.3 does not sanction, kept because a malformed condition that skips
    /// a branch is a page with something missing from it, where the numeric reading is the one
    /// this evaluator has always taken and the one a producer meant.
    #[test]
    fn a_conditions_number_is_true_exactly_when_it_is_not_zero() {
        assert_eq!(calculator("{ true { 10 } { 20 } ifelse }", &[]), vec![10.0]);
        assert_eq!(
            calculator("{ false { 10 } { 20 } ifelse }", &[]),
            vec![20.0]
        );
        assert_eq!(calculator("{ 1 { 10 } { 20 } ifelse }", &[]), vec![10.0]);
        assert_eq!(calculator("{ 0 { 10 } { 20 } ifelse }", &[]), vec![20.0]);
        assert_eq!(calculator("{ -0.5 { 10 } { 20 } ifelse }", &[]), vec![10.0]);
    }

    /// The integer operators truncate a real operand rather than refusing it.
    ///
    /// §B.2 types `idiv` and `mod` on integers and §B.3 types `bitshift`'s first operand as one,
    /// so a real is §7.3.3's "real number … present when an integer is expected". This is what
    /// the arms did when nothing could tell a real from an integer, and it stays the answer.
    #[test]
    fn an_integer_operator_truncates_a_real_operand() {
        assert_eq!(typed("{ 7.5 2 idiv }", &[]), vec![Value::Integer(3)]);
        assert_eq!(typed("{ 7.5 2 mod }", &[]), vec![Value::Integer(1)]);
        assert_eq!(typed("{ 1.5 3 bitshift }", &[]), vec![Value::Integer(8)]);
        assert_eq!(typed("{ 6.9 3.9 and }", &[]), vec![Value::Integer(2)]);
    }

    /// §B.3's `bitshift`: positive is left, and the PostScript Language Reference's definition
    /// shifts zeros in from either end of a 32-bit two's-complement integer (ADR 2811).
    ///
    /// The negative lines are where that shows: a right shift of a negative value clears its
    /// sign bit, and a shift past the width leaves nothing. Planted against the sign-preserving
    /// shift this arm used to make, the `-8 -1` and `-1 -1` lines fail.
    #[test]
    fn a_bit_shift_moves_left_for_a_positive_count_and_shifts_zeros_in_going_right() {
        assert_eq!(calculator("{ 1 3 bitshift }", &[]), vec![8.0]);
        assert_eq!(calculator("{ 8 -3 bitshift }", &[]), vec![1.0]);
        assert_eq!(calculator("{ 5 0 bitshift }", &[]), vec![5.0]);
        assert_eq!(calculator("{ -8 1 bitshift }", &[]), vec![-16.0]);
        assert_eq!(
            typed("{ -8 -1 bitshift }", &[]),
            vec![Value::Integer(2_147_483_644)]
        );
        assert_eq!(
            typed("{ -1 -1 bitshift }", &[]),
            vec![Value::Integer(i32::MAX)]
        );
        assert_eq!(calculator("{ -8 -40 bitshift }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 8 -40 bitshift }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 8 40 bitshift }", &[]), vec![0.0]);
        assert_eq!(calculator("{ 1 31 bitshift }", &[]), vec![-2_147_483_648.0]);
    }

    /// A program that underflows must not panic, and must still answer.
    #[test]
    fn an_underflowing_program_yields_a_value_rather_than_panicking() {
        assert_eq!(calculator("{ add }", &[]), vec![0.0]);
        assert_eq!(calculator("{ pop pop pop }", &[]), Vec::<f32>::new());
        assert_eq!(calculator("{ 5 index }", &[]), vec![0.0]);
    }

    /// A program that only pushes must not exhaust memory.
    #[test]
    fn an_unbounded_push_is_bounded() {
        let source = format!("{{ {} }}", "1 dup ".repeat(2000));
        let values = calculator(&source, &[]);
        assert!(
            values.len() <= super::MAX_STACK,
            "stack grew to {}",
            values.len()
        );
    }

    #[test]
    fn a_program_with_an_unknown_operator_is_refused() {
        assert!(compile_postscript(b"{ 1 frobnicate }").is_err());
        assert!(
            compile_postscript(b"{ 1 { 2 } }").is_err(),
            "a procedure needs if or ifelse"
        );
    }

    /// §7.10.5.1 admits comments, and §7.2.4 ends one at the end of its line.
    ///
    /// The words inside a comment are not tokens of the program, whatever they spell (ADR 0361).
    /// A compiler that split the whole stream on white space first and then skipped a single
    /// token after each PERCENT SIGN would refuse the first of these and compile the second and
    /// third into a program the file does not contain.
    #[test]
    fn a_comment_runs_to_the_end_of_its_line() {
        // The project owner's own file, whose first line is exactly this shape: the word
        // after the sign is not an operator, so the old rule reached `Math` and refused.
        assert_eq!(
            calculator(
                "{\n% BBP Math for Pi (leaves 3.141 on stack)\n7 3 sub\n}",
                &[]
            ),
            vec![4.0]
        );
        // The silent half, and the reason this is a defect rather than an inconvenience:
        // every word after the first was compiled, so the comment added two instructions.
        assert_eq!(
            calculator("{\n% add 100 mul here\n7 3 sub\n}", &[]),
            vec![4.0]
        );
        // A comment need not start a line, and the token before it must survive.
        assert_eq!(calculator("{ 7 3 sub % subtract\n}", &[]), vec![4.0]);
        // A CARRIAGE RETURN ends a line as much as a LINE FEED does (§7.2.3), and this is the
        // shape of the one commented type 4 program in 67 461 documents: a `Separation` tint
        // transform naming its CMYK components, with CARRIAGE RETURN endings and not one LINE
        // FEED anywhere (`SafeDocs` cc-main-2021-31 5097152.pdf object 19, ADR 0361). A cut
        // that looked only for LINE FEED would read the whole program as one comment.
        assert_eq!(
            calculator("{\r0 %c\r0 %m\r0 %y\r3 index %k\r5 -1 roll pop\r}", &[0.25]),
            vec![0.0, 0.0, 0.0, 0.25]
        );
        // A comment separates the tokens either side of it rather than joining them: with
        // the comment removed and nothing left in its place, this would read `4dup`.
        assert_eq!(calculator("{ 4% squared\ndup mul }", &[]), vec![16.0]);
        // A brace inside a comment is text, not structure.
        assert_eq!(
            calculator("{ 1 % { two } if\n7 3 sub }", &[]),
            vec![1.0, 4.0]
        );
    }

    /// The half of the same defect that reported nothing, which is the expensive half.
    ///
    /// Every comment here is one whose words are *all* valid tokens, which is what a comment
    /// looks like when it quotes the arithmetic below it. Skipping one token after the PERCENT
    /// SIGN then compiled the rest into the program: no error, no report, and a function that
    /// computes something the file does not contain — in a shading or a tint transform, a
    /// plausible picture in the wrong colours.
    #[test]
    fn a_comments_words_are_not_instructions() {
        // Old rule: `mul` compiled, so the result was 4 × nothing = 0.
        assert_eq!(calculator("{ 7 3 sub % 100 mul\n}", &[]), vec![4.0]);
        // Old rule: `1 add` compiled, so the result was one too many.
        assert_eq!(calculator("{ 7 3 sub % add 1 add\n}", &[]), vec![4.0]);
        // Old rule: `2 mul` compiled ahead of the line it describes.
        assert_eq!(calculator("{ % dup 2 mul\n7 3 sub }", &[]), vec![4.0]);
        // A brace inside such a comment took the block structure with it.
        assert_eq!(calculator("{ 1 % { 2 } if\n7 3 sub }", &[]), vec![1.0, 4.0]);
    }

    /// A comment cannot change what a program computes, whatever it says.
    ///
    /// The unit-level half of the fixture pair in `test-scenes`: two programs written out
    /// separately, differing only in comments, compiling to the same instructions.
    #[test]
    fn commenting_a_program_does_not_change_it() {
        let commented = "{\n\
             % dup mul squares the input\n\
             dup mul\n\
             % 1 add\n\
             1 add\n\
             }";
        let plain = "{\n\
             dup mul\n\
             1 add\n\
             }";
        assert_eq!(
            compile_postscript(commented.as_bytes()).expect("compiles"),
            compile_postscript(plain.as_bytes()).expect("compiles")
        );
    }

    /// The real shape of a `Separation` tint transform, which is the commonest type 4 use.
    #[test]
    fn a_tint_transform_shaped_program_evaluates() {
        // One input, four CMYK outputs: tint 0 is white, tint 1 is full cyan.
        let out = calculator(
            "{ dup 0 mul exch dup 0 mul exch dup 0 mul exch 1 mul }",
            &[0.5],
        );
        assert_eq!(out, vec![0.0, 0.0, 0.0, 0.5]);
    }

    /// The one operator that can produce a non-number, and the clause that stops it escaping.
    ///
    /// §B.2's `exp` raises a base to a power, and a negative base with a fractional exponent has
    /// no real answer. §7.10.5.3 makes `/Range` required for a type 4 function — "The Domain and
    /// Range entries shall both be required" — and the range clamp is where a `NaN` stops, so no
    /// caller of [`Function::eval`] can be handed one. Checked through a real function rather
    /// than through the calculator, because the calculator is the half of the path without the
    /// clause in it.
    #[test]
    fn a_program_that_computes_no_real_number_still_answers_within_its_range() {
        let program = "{ pop -8 0.5 exp }";
        let source = format!(
            "%PDF-1.7\n1 0 obj\n<< /FunctionType 4 /Domain [0 1] /Range [0 1] /Length {} >>\n\
             stream\n{program}\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n",
            program.len().saturating_add(1)
        );
        let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        let function = Function::parse(&document, &object).expect("parses");

        let out = function.eval(&[0.5]);
        assert_eq!(out.len(), 1);
        for value in out {
            assert!(
                value.is_finite(),
                "a non-number reached a caller as {value}"
            );
            assert!((0.0..=1.0).contains(&value));
        }
    }

    /// Building a function needs a document, so this exercises the smallest real one.
    #[test]
    fn an_exponential_function_interpolates_between_its_endpoints() {
        let source = b"%PDF-1.7\n1 0 obj\n<< /FunctionType 2 /Domain [0 1] \
                       /C0 [0 0 0] /C1 [1 0.5 0] /N 1 >>\nendobj\n\
                       trailer\n<< /Root 1 0 R >>\n";
        let document = pdf_syntax::Document::open(source.to_vec()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        let function = Function::parse(&document, &object).expect("parses");

        assert_eq!(function.eval(&[0.0]), vec![0.0, 0.0, 0.0]);
        assert_eq!(function.eval(&[1.0]), vec![1.0, 0.5, 0.0]);
        assert_eq!(function.eval(&[0.5]), vec![0.5, 0.25, 0.0]);
        // Inputs outside the domain are clipped, not extrapolated.
        assert_eq!(function.eval(&[-5.0]), vec![0.0, 0.0, 0.0]);
        assert_eq!(function.eval(&[5.0]), vec![1.0, 0.5, 0.0]);
        // A function with no `/Bounds` declares no discontinuity.
        assert_eq!(function.breakpoints(), [] as [f32; 0]);
    }

    /// Table 39's eight `/BitsPerSample` widths, each read back as the value it encodes.
    ///
    /// §7.10.2, Table 39:
    ///
    /// > Valid values shall be 1 , 2 , 4 , 8 , 12 , 16 , 24 , and 32 .
    ///
    /// **Eight** — a count a row naming a whole test *file* as its evidence can misstate, which is
    /// why this test exists. Each
    /// width is checked at both ends of a two-sample table, because the sample-to-output map is
    /// `Interpolate(sample, 0, 2^BitsPerSample − 1, …)` and a width read wrongly moves the
    /// divisor rather than the samples: the endpoints are exactly where that shows.
    ///
    /// A width the clause does not list is refused rather than rounded to the nearest one.
    #[test]
    fn every_width_table_39_lists_is_read_and_no_other() {
        /// Two samples, first all zero bits and second all one bits, at `bits` wide.
        fn two_samples(bits: u32) -> String {
            // `0` then `2^bits − 1`, packed big-endian and byte-aligned at the end: for every
            // width the clause lists, two samples occupy a whole number of bytes.
            let total = (bits as usize).saturating_mul(2).div_ceil(8);
            let mut bytes = vec![0u8; total];
            // The second sample's bits are the trailing `bits` of the buffer.
            for index in 0..bits as usize {
                let at = (bits as usize).saturating_add(index);
                if let Some(byte) = bytes.get_mut(at / 8) {
                    *byte |= 0x80 >> (at % 8);
                }
            }
            bytes.iter().fold(String::new(), |mut out, byte| {
                use std::fmt::Write as _;
                let _ = write!(out, "{byte:02X}");
                out
            })
        }

        for bits in [1u32, 2, 4, 8, 12, 16, 24, 32] {
            let hex = two_samples(bits);
            let source = format!(
                "%PDF-1.7\n1 0 obj\n<< /FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] \
                 /BitsPerSample {bits} /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\n\
                 endstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n",
                hex.len().saturating_add(1)
            );
            let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
            let object = document.get(pdf_syntax::ObjectId {
                number: 1,
                generation: 0,
            });
            let function = Function::parse(&document, &object)
                .unwrap_or_else(|error| panic!("/BitsPerSample {bits}: {error}"));
            assert_eq!(
                function.eval(&[0.0]),
                vec![0.0],
                "{bits} bits at the low end"
            );
            assert_eq!(
                function.eval(&[1.0]),
                vec![1.0],
                "{bits} bits at the high end"
            );
        }

        // Not a value the clause lists, so not a function.
        let source = "%PDF-1.7\n1 0 obj\n<< /FunctionType 0 /Domain [0 1] /Range [0 1] \
                      /Size [2] /BitsPerSample 5 /Length 1 >>\nstream\n\x00\nendstream\nendobj\n\
                      trailer\n<< /Root 1 0 R >>\n";
        let document = pdf_syntax::Document::open(source.as_bytes().to_vec()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        assert!(
            Function::parse(&document, &object).is_err(),
            "5 is not a width"
        );
    }

    /// A Type 0 function built from its dictionary's entries and its samples, one byte each.
    fn sampled_function(entries: &str, samples: &[u8]) -> Result<Function, FunctionError> {
        let hex = samples.iter().fold(String::new(), |mut out, byte| {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02X}");
            out
        });
        let source = format!(
            "%PDF-1.7\n1 0 obj\n<< /FunctionType 0 {entries} /BitsPerSample 8 \
             /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\nendobj\n\
             trailer\n<< /Root 1 0 R >>\n",
            hex.len().saturating_add(1)
        );
        let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        Function::parse(&document, &object)
    }

    /// §7.10.2's EXAMPLE 2, the clause's own sampled function: 4-bit samples in 21 columns and
    /// 31 rows over the domain [-1.0 1.0] in both inputs, stored in 326 bytes.
    ///
    /// > The first byte contains the sample for the point (-1.0, -1.0) in the high-order 4 bits
    /// > and the sample for the point (-0.9, -1.0) in the low-order 4 bits.
    ///
    /// So the encoding maps from the function's `/Domain` — "ei = Interpolate (x i ′ , Domain2i ,
    /// Domain 2i+1 , Encode 2i , Encode 2i+1 )" — and -0.9 is the second column. Each grid point
    /// reads back its own sample, decoded onto [-1.0 1.0].
    #[test]
    fn example_2_reads_each_point_of_its_domain_from_its_own_sample() {
        /// The fixture's 4-bit sample at column `x` and row `y`.
        fn sample(x: usize, y: usize) -> u8 {
            u8::try_from((x + 2 * y) % 16).expect("below sixteen")
        }
        let mut nibbles = Vec::new();
        for y in 0..31 {
            for x in 0..21 {
                nibbles.push(sample(x, y));
            }
        }
        let bytes: Vec<u8> = nibbles
            .chunks(2)
            .map(|pair| (pair[0] << 4) | pair.get(1).copied().unwrap_or(0))
            .collect();
        assert_eq!(bytes.len(), 326, "the clause's own arithmetic, rounded up");
        let hex = bytes.iter().fold(String::new(), |mut out, byte| {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02X}");
            out
        });
        let source = format!(
            "%PDF-1.7\n14 0 obj\n<</FunctionType 0 /Domain [-1.0 1.0 -1.0 1.0] /Size [21 31] \
             /Encode [0  20 0 30] /BitsPerSample 4 /Range [-1.0 1.0] /Decode [-1.0 1.0] \
             /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\nendobj\n\
             trailer\n<< /Root 14 0 R >>\n",
            hex.len().saturating_add(1)
        );
        let document = pdf_syntax::Document::open(source.into_bytes()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 14,
            generation: 0,
        });
        let function = Function::parse(&document, &object).expect("the clause's own example");
        let decoded = |raw: u8| -1.0 + 2.0 * f32::from(raw) / 15.0;
        for (x, y) in [(0, 0), (1, 0), (10, 15), (20, 30), (7, 22)] {
            #[expect(clippy::cast_precision_loss, reason = "a grid index below 31")]
            let point = [-1.0 + 0.1 * x as f32, -1.0 + 2.0 * y as f32 / 30.0];
            let found = function.eval(&point);
            assert!(
                (found[0] - decoded(sample(x, y))).abs() < 1e-5,
                "{point:?} should read column {x}, row {y}: {found:?}"
            );
        }
    }

    /// `p(x) = x³ + 2x + 10`, the known cubic the `/Order 3` fixtures sample at the integers.
    fn known_cubic(x: f32) -> f32 {
        x * x * x + 2.0 * x + 10.0
    }

    /// `/Order 3` reproduces a cubic exactly, at its samples and between them, in the end pieces
    /// as well as the middle ones (ADR 1636's not-a-knot spline). Linear interpolation of the same
    /// samples misses it between them by as much as 1.875 at x = 2.5.
    #[test]
    fn an_order_3_function_reproduces_a_cubic_at_and_between_its_samples() {
        let samples: Vec<u8> = (0..6u8)
            .map(|x| u8::try_from(u32::from(x).pow(3) + 2 * u32::from(x) + 10).expect("< 256"))
            .collect();
        let entries = "/Domain [0 5] /Range [0 255] /Decode [0 255] /Size [6]";
        let spline = sampled_function(&format!("{entries} /Order 3"), &samples).expect("parses");
        let linear = sampled_function(entries, &samples).expect("parses");
        for step in 0..=20u8 {
            let x = f32::from(step) / 4.0;
            let found = spline.eval(&[x])[0];
            assert!(
                (found - known_cubic(x)).abs() < 1e-3,
                "the spline at {x} is {found}, the cubic {}",
                known_cubic(x)
            );
        }
        assert!((linear.eval(&[2.5])[0] - 32.5).abs() < 1e-4);
        assert!((spline.eval(&[2.5])[0] - 30.625).abs() < 1e-3);
    }

    /// The tensor product reproduces a polynomial of degree three in each input, here
    /// `x³ − 2x² + y³ + xy + 5` over a 5 × 4 table.
    #[test]
    fn an_order_3_function_of_two_inputs_reproduces_a_bicubic() {
        let f = |x: f32, y: f32| x * x * x - 2.0 * x * x + y * y * y + x * y + 5.0;
        let mut samples = Vec::new();
        for y in 0..4u8 {
            for x in 0..5u8 {
                let (i, j) = (i32::from(x), i32::from(y));
                let value = i.pow(3) - 2 * i * i + j.pow(3) + i * j + 5;
                samples.push(u8::try_from(value).expect("between 0 and 255"));
            }
        }
        let spline = sampled_function(
            "/Domain [0 4 0 3] /Range [0 255] /Decode [0 255] /Size [5 4] /Order 3",
            &samples,
        )
        .expect("parses");
        for (x, y) in [
            (0.0, 0.0),
            (0.3, 2.7),
            (1.5, 1.5),
            (3.9, 0.2),
            (4.0, 3.0),
            (2.25, 1.75),
        ] {
            let found = spline.eval(&[x, y])[0];
            assert!(
                (found - f(x, y)).abs() < 1e-3,
                "({x}, {y}): {found} against {}",
                f(x, y)
            );
        }
    }

    /// The not-a-knot spline's behaviour at the ends: its first two pieces are one cubic, and so
    /// are its last two, which is the end condition (ADR 1636). In the middle the pieces meet at a
    /// knot with a third derivative that jumps, which is what makes it a spline rather than one
    /// polynomial through every sample.
    ///
    /// Each check fits the cubic through four values of the spline across two pieces and asks it
    /// for a fifth: the end pieces agree with it, the middle ones do not.
    #[test]
    fn an_order_3_splines_two_end_pieces_are_one_cubic() {
        /// The cubic through `(xs[k], ys[k])`, at `x`.
        fn lagrange(xs: [f32; 4], ys: [f32; 4], x: f32) -> f32 {
            let mut sum = 0.0;
            for k in 0..4 {
                let mut term = ys[k];
                for j in 0..4 {
                    if j != k {
                        term *= (x - xs[j]) / (xs[k] - xs[j]);
                    }
                }
                sum += term;
            }
            sum
        }
        let samples = [0u8, 200, 50, 255, 10, 120, 30];
        // A `/Range` wider than the decoded samples, so that the spline's overshoot is not
        // clipped and the pieces can be read as the polynomials they are.
        let spline = sampled_function(
            "/Domain [0 6] /Range [-1000 1000] /Decode [0 255] /Size [7] /Order 3",
            &samples,
        )
        .expect("parses");
        let at = |x: f32| spline.eval(&[x])[0];
        for (index, sample) in samples.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "an index below seven")]
            let x = index as f32;
            assert!(
                (at(x) - f32::from(*sample)).abs() < 1e-3,
                "through sample {index}"
            );
        }
        let across = |xs: [f32; 4], probe: f32| (lagrange(xs, xs.map(at), probe) - at(probe)).abs();
        assert!(
            across([0.0, 0.5, 1.5, 2.0], 1.25) < 1e-2,
            "the first two pieces"
        );
        assert!(
            across([4.0, 4.5, 5.5, 6.0], 4.75) < 1e-2,
            "the last two pieces"
        );
        assert!(
            across([2.0, 2.5, 3.5, 4.0], 3.25) > 1.0,
            "two middle pieces are not one cubic"
        );
    }

    /// "If Size is less than 4, cubic spline interpolation is not possible and Order 3 shall be
    /// ignored if specified" — in every dimension, since the entry is one order for the function;
    /// and an order Table 39 does not list is refused.
    #[test]
    fn order_3_below_four_samples_is_ignored_and_an_unlisted_order_refused() {
        let points: [&[f32]; 3] = [&[0.1, 0.7], &[0.5, 0.5], &[0.83, 0.2]];
        for (entries, samples) in [
            ("/Domain [0 1] /Range [0 1] /Size [3]", vec![0u8, 255, 0]),
            ("/Domain [0 1] /Range [0 1] /Size [2]", vec![10u8, 240]),
            (
                "/Domain [0 1 0 1] /Range [0 1] /Size [4 3]",
                vec![0u8, 80, 160, 240, 30, 90, 150, 210, 255, 0, 255, 0],
            ),
        ] {
            let ignored =
                sampled_function(&format!("{entries} /Order 3"), &samples).expect("parses");
            let linear =
                sampled_function(&format!("{entries} /Order 1"), &samples).expect("parses");
            for point in points {
                // A function of one input reads the first coordinate and clips nothing else.
                assert_eq!(
                    ignored.eval(point),
                    linear.eval(point),
                    "{entries} at {point:?}"
                );
            }
        }
        assert!(
            sampled_function(
                "/Domain [0 1] /Range [0 1] /Size [4] /Order 2",
                &[0, 1, 2, 3]
            )
            .is_err()
        );
    }

    /// A nested stitching function's bounds come back in the *outer* domain.
    ///
    /// This is `issue10572.pdf`'s shape reduced to two bands: an outer type 3 over `[-2, 2]`
    /// with one bound at 0, whose two sub-functions are each a type 3 over `[0, 1]` with two
    /// equal bounds at 0.5 — the way a producer writes a step. The steps are therefore at
    /// -1 and +1 in the outer domain, and the bound between them at 0, and getting there
    /// needs `/Encode` undone twice.
    #[test]
    fn a_nested_stitching_functions_steps_map_to_the_outer_domain() {
        let source = b"%PDF-1.7\n            1 0 obj\n<< /FunctionType 3 /Domain [-2 2] /Bounds [0] /Encode [0 1 0 1]             /Functions [2 0 R 2 0 R] >>\nendobj\n            2 0 obj\n<< /FunctionType 3 /Domain [0 1] /Bounds [0.5 0.5] /Encode [0 1 0 1 0 1]             /Functions [3 0 R 3 0 R 3 0 R] >>\nendobj\n            3 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>\nendobj\n            trailer\n<< /Root 1 0 R >>\n";
        let document = pdf_syntax::Document::open(source.to_vec()).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 1,
            generation: 0,
        });
        let function = Function::parse(&document, &object).expect("parses");

        let breaks = function.breakpoints();
        assert_eq!(breaks.len(), 3, "{breaks:?}");
        for (found, expected) in breaks.iter().zip([-1.0, 0.0, 1.0]) {
            assert!(
                (found - expected).abs() < 1e-5,
                "{breaks:?} should be [-1, 0, 1]"
            );
        }
    }

    /// The instructions a source compiles to, with [`super::fold_constants`] applied as
    /// `parse_postscript` applies it.
    fn folded(source: &str, inputs: usize) -> Vec<Instruction> {
        let program = compile_postscript(source.as_bytes()).expect("compiles");
        super::fold_constants(&program, inputs).unwrap_or(program)
    }

    /// The program run twice — as compiled and as folded — so that the fold is checked against
    /// the thing it claims to be equal to rather than against a value written down here.
    ///
    /// Bit patterns and discriminants, because the whole argument for folding is that it changes
    /// nothing: a `-0.0` where a `0.0` was, or a real where an integer was, is a difference `==`
    /// hides and seven of Table 42's operators can see.
    fn agrees(source: &str, inputs: &[f32]) -> Vec<Value> {
        let program = compile_postscript(source.as_bytes()).expect("compiles");
        let start =
            |values: &[f32]| -> Vec<Value> { values.iter().copied().map(Value::Real).collect() };
        let mut plain = start(inputs);
        evaluate_postscript(&program, &mut plain);
        let folded = super::fold_constants(&program, inputs.len()).unwrap_or(program);
        let mut after = start(inputs);
        evaluate_postscript(&folded, &mut after);
        assert_eq!(plain.len(), after.len(), "{source} left a different depth");
        for (before, now) in plain.iter().zip(after.iter()) {
            assert_eq!(
                std::mem::discriminant(before),
                std::mem::discriminant(now),
                "{source} changed a value's type: {before:?} against {now:?}"
            );
            assert_eq!(
                before.number().to_bits(),
                now.number().to_bits(),
                "{source} changed a value: {before:?} against {now:?}"
            );
        }
        plain
    }

    /// A run of literals is one value, and the compiler is what computes it.
    #[test]
    fn a_program_of_literals_becomes_the_value_it_computes() {
        assert_eq!(
            folded("{ 2 3 add 4 mul }", 0),
            vec![Instruction::Push(Value::Integer(20))]
        );
        agrees("{ 2 3 add 4 mul }", &[]);
    }

    /// An island may not reach below the stack it built, because what is under it is the
    /// document's own input and no compiler knows that.
    #[test]
    fn an_island_stops_where_it_would_read_an_input() {
        assert_eq!(
            folded("{ 2 add }", 1),
            vec![
                Instruction::Push(Value::Integer(2)),
                Instruction::Operator(Operator::Add),
            ]
        );
        // …and the literals after it are their own island, which stops at the second `add`.
        assert_eq!(
            folded("{ 2 add 3 4 add add }", 1),
            vec![
                Instruction::Push(Value::Integer(2)),
                Instruction::Operator(Operator::Add),
                Instruction::Push(Value::Integer(7)),
                Instruction::Operator(Operator::Add),
            ]
        );
        agrees("{ 2 add 3 4 add add }", &[5.0]);
    }

    /// A fold shortens the program, so every jump over one has to move with it.
    #[test]
    fn a_jump_over_a_fold_still_lands_where_it_did() {
        let source = "{ 0 gt { 2 3 add } { 10 4 sub } ifelse }";
        assert_eq!(
            folded(source, 1),
            vec![
                Instruction::Push(Value::Integer(0)),
                Instruction::Operator(Operator::Gt),
                // The else arm, which the fold moved from 7 to 5…
                Instruction::JumpUnless(5),
                Instruction::Push(Value::Integer(5)),
                // …and the instruction past the end, which it moved from 10 to 6.
                Instruction::Jump(6),
                Instruction::Push(Value::Integer(6)),
            ]
        );
        assert_eq!(agrees(source, &[1.0]), vec![Value::Integer(5)]);
        assert_eq!(agrees(source, &[-1.0]), vec![Value::Integer(6)]);
    }

    /// §B.5's three counting operators move values without reading them, so a fold has to carry
    /// the count as well as the window it names.
    #[test]
    fn the_counting_operators_fold_with_their_windows() {
        assert_eq!(agrees("{ 1 2 3 3 1 roll }", &[]).len(), 3);
        assert_eq!(agrees("{ 1 2 2 index }", &[]).len(), 3);
        assert_eq!(agrees("{ 1 2 2 copy }", &[]).len(), 4);
        // A count that reaches below the island is not the island's to fold.
        agrees("{ 1 2 3 index }", &[7.0, 8.0]);
        agrees("{ 1 3 1 roll }", &[7.0, 8.0]);
    }

    /// The operators whose two evaluations may disagree are exactly the ones a fold removes,
    /// wherever their operands are the program's own literals.
    #[test]
    fn an_inexact_operator_over_literals_is_gone_after_folding() {
        for source in [
            "{ 1 3 div }",
            "{ 16 2 exp }",
            "{ 2 sqrt }",
            "{ 1 1 atan }",
            "{ 2 ln }",
        ] {
            let program = folded(source, 0);
            assert!(
                matches!(program.as_slice(), [Instruction::Push(_)]),
                "{source} folded to {program:?}"
            );
            agrees(source, &[]);
        }
    }

    /// Every arm of [`super::apply_operator`] driven through the fold, so that an operator whose
    /// arity this pass has wrong is caught by the depth it leaves rather than by a corpus page.
    #[test]
    fn folding_agrees_with_the_evaluator_over_every_operator() {
        for source in [
            "{ 3 abs 2 add 7 atan 3 ceiling 1 cos 2.6 cvi 3 cvr 2 div add }",
            "{ 2 3 exp 1.5 floor 7 2 idiv 3 ln 4 log 7 3 mod mul add }",
            "{ 3 neg 2.5 round 30 sin 4 sqrt 5 2 sub 9.9 truncate add add add add add }",
            "{ 6 3 and 1 2 bitshift 3 3 eq true 4 5 ge 6 7 gt and and }",
            "{ 8 9 le 9 8 lt 1 2 ne false not 5 6 or 3 5 xor }",
            "{ 1 2 3 2 copy 4 dup exch 1 index pop 3 1 roll }",
            // A negative or zero count is the arm each of the three takes on its own operands.
            "{ 1 2 0 copy 1 -1 roll 5 -2 index }",
            // Nested conditionals over folded arms, which is where the jump map earns its place.
            "{ 0 gt { 1 2 add 0 gt { 3 4 mul } { 5 6 mul } ifelse } { 7 8 add } ifelse }",
            // An `if` with no else, whose target is the instruction after the arm.
            "{ 1 2 add 0 gt { 9 9 mul } if }",
        ] {
            for inputs in [&[1.0f32][..], &[-1.0][..], &[0.0][..]] {
                agrees(source, inputs);
            }
        }
    }

    /// §7.10.5.3's underflow is not a reason to leave a program alone.
    ///
    /// The witness page reads past the bottom of its own operand stack in three places, and the
    /// first version of this pass declined the whole program for it — which would have left the
    /// one document the pass was written for exactly where it was. The walk runs each operator
    /// over the window that is actually there, so [`super::EMPTY_STACK`] costs it nothing.
    #[test]
    fn a_program_that_underflows_is_still_folded_where_it_can_be() {
        assert_eq!(
            folded("{ pop pop pop 4 5 add }", 0),
            vec![
                Instruction::Operator(Operator::Pop),
                Instruction::Operator(Operator::Pop),
                Instruction::Operator(Operator::Pop),
                Instruction::Push(Value::Integer(9)),
            ]
        );
        agrees("{ pop pop pop 4 5 add }", &[1.0]);
        agrees("{ 3 index 2 add }", &[1.0, 2.0]);
    }

    /// The witness this pass was written from, and the claim that matters about it.
    ///
    /// `doc/corpora-own/pi_seven_segment.pdf` draws π's first four digits on a seven-segment
    /// display, and every operand of every `div` and `exp` in it is a literal: the BBP series it
    /// evaluates once per device pixel is a *constant*. After folding, no operator that WGSL
    /// 15.7.4.1 gives an error budget is left in the program a device is handed — which is what
    /// lets that device evaluate the shading under raster's agreement rule unweakened. ADR 0406.
    #[test]
    fn the_witness_pages_program_keeps_no_inexact_operator() {
        use pdf_render::{ProgramOperator, ProgramStep};

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/corpora-own/pi_seven_segment.pdf");
        let bytes = std::fs::read(&path).expect("the witness is in the repository");
        let document = pdf_syntax::Document::open(bytes).expect("opens");
        let object = document.get(pdf_syntax::ObjectId {
            number: 6,
            generation: 0,
        });
        let function = Function::parse(&document, &object).expect("parses");
        let steps = function
            .device_program([0.0, 1.0, 0.0, 1.0])
            .expect("every operator lowers");

        let inexact: Vec<ProgramOperator> = steps
            .iter()
            .filter_map(|step| match step {
                ProgramStep::Operator(
                    operator @ (ProgramOperator::Div
                    | ProgramOperator::Exp
                    | ProgramOperator::Atan
                    | ProgramOperator::Ln
                    | ProgramOperator::Log
                    | ProgramOperator::Sin
                    | ProgramOperator::Cos
                    | ProgramOperator::Sqrt),
                ) => Some(*operator),
                _ => None,
            })
            .collect();
        assert!(inexact.is_empty(), "{inexact:?} survived the fold");
    }

    /// A read taken as bytes is the read a bit at a time, at every width §7.10.2 and §8.7.4.5.5
    /// admit and from every alignment, including the reads that run past the end and the position
    /// each leaves (ADR 2332).
    #[test]
    fn a_read_taken_as_bytes_is_the_read_a_bit_at_a_time() {
        let data: Vec<u8> = (0_u32..23)
            .map(|index| u8::try_from(index.wrapping_mul(149).wrapping_add(31) % 256).unwrap_or(0))
            .collect();
        for width in [1, 2, 4, 8, 12, 16, 24, 32] {
            for lead in [0, 1, 3, 4, 7, 8, 16] {
                let (mut fast, mut slow) =
                    (super::BitReader::new(&data), super::BitReader::new(&data));
                assert_eq!(fast.read(lead), slow.read_bit_by_bit(lead));
                loop {
                    let (taken, expected) = (fast.read(width), slow.read_bit_by_bit(width));
                    assert_eq!(taken, expected, "{width} bits after a lead of {lead}");
                    assert_eq!(
                        fast.position(),
                        slow.position(),
                        "{width} bits after {lead}"
                    );
                    if expected.is_none() {
                        break;
                    }
                }
            }
        }
    }

    /// `levels` stitching functions from object 1, each naming the next `width` times, over one
    /// type 2 function.
    fn stitched(levels: u32, width: usize) -> pdf_syntax::Document {
        use std::fmt::Write as _;

        let mut file = String::from("%PDF-1.7\n");
        for number in 1..=levels {
            let next = number.saturating_add(1);
            let _ = write!(
                file,
                "{number} 0 obj\n<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] \
                 /Encode [{}] >>\nendobj\n",
                format!("{next} 0 R ").repeat(width),
                "0.5 ".repeat(width.saturating_sub(1)),
                "0 1 ".repeat(width)
            );
        }
        let last = levels.saturating_add(1);
        let _ = write!(
            file,
            "{last} 0 obj\n<< /FunctionType 2 /Domain [0 1] /N 1 >>\nendobj\n%%EOF\n"
        );
        pdf_syntax::Document::open(file.into_bytes()).expect("a scan finds the objects")
    }

    /// The functions a walk of the built tree visits, one for each path, and its height: what
    /// every walk here is made of, counted.
    fn visited(function: &Function) -> (usize, usize) {
        let Kind::Stitching { functions, .. } = &function.kind else {
            return (1, 0);
        };
        functions.iter().map(visited).fold((1, 1), |sum, member| {
            (
                sum.0.saturating_add(member.0),
                sum.1.max(member.1.saturating_add(1)),
            )
        })
    }

    /// Review 3170's C03, by a count of visits: whatever the graph, a function that is built is a
    /// tree of at most `MAX_FUNCTIONS` members no taller than `MAX_STITCH_DEPTH`, and the measures
    /// stored at the build are the walk's own. One more level of the same doubling is refused.
    #[test]
    fn a_built_function_is_walked_in_at_most_the_functions_it_was_charged() {
        let root = pdf_syntax::Object::Reference(pdf_syntax::ObjectId::new(1, 0));
        for (levels, width, functions) in [(1, 4000, 4001), (3, 15, 3616), (7, 3, 3280)] {
            let document = stitched(levels, width);
            let function = Function::parse(&document, &root).expect("a tree within the budget");
            let (visits, height) = visited(&function);
            assert_eq!(visits, functions, "{levels} levels of {width}");
            assert_eq!(function.extent.functions, visits);
            assert_eq!(function.extent.height, height);
            assert!(visits <= MAX_FUNCTIONS && height <= MAX_STITCH_DEPTH);
            assert!(function.breakpoints().contains(&0.5));
        }
        for (levels, width) in [(4, 15), (8, 3), (8, 500)] {
            let error = Function::parse(&stitched(levels, width), &root)
                .expect_err("a tree past the budget");
            assert_eq!(error.bound(), Some("colour/function-tree-functions"));
        }
    }
}
