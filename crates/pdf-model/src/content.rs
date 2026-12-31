//! Interpreting a content stream into a resolved display list.
//!
//! This is where PDF's graphics state machine is executed, and executed *once*. Every
//! command that comes out carries its absolute transform and an explicit clip, so the
//! backends contain no PDF semantics at all — which is what lets the CPU backend serve as
//! an oracle for the GPU one. See `pdf-render`.
//!
//! # Unsupported content is reported, never silently dropped
//!
//! Ignoring what cannot be drawn would produce a page that looks plausible and is wrong, which
//! is the single most dangerous failure mode for a viewer — and it would make the comparison
//! harness report a pass on a page missing half its content.
//!
//! So [`Interpretation`] carries a list of what it could not draw. A caller can render the
//! partial page *and* know it is partial: the viewer can say so, and the harness can
//! exclude the page from comparison rather than reporting a false difference.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use pdf_render::{
    BlendMode, ClipId, Color, DisplayList, LineCap, LineJoin, Paint, Point, Rect, Size, SoftMaskId,
    Stroke, Transform,
};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::black_generation::BlackGeneration;
use crate::colour::{ColourSpace, Compositing};
use crate::icc::Rendering;
use crate::narrowing::finite;
use crate::page::Page;
use crate::reference::Supply;

pub use crate::transfer::Transfer;
use colour::{BlackPoint, Intent, output_intent_space};
use ext_gstate::TransferState;
use font::{Font, FontKey, FontOrigin};
use marked::ElementsMet;
use overprint::ProcessTints;
use pattern::{PatternInitial, PatternPaint};
use text::FontAccounts;
use transparency::{PagePress, Readings, page_blending_space, page_cmyk_group, page_press};

pub(crate) use ext_gstate::resources_blend;

mod annotations;
mod clipped;
mod closed_chain;
mod colour;
mod colour_marks;
mod content_index;
pub mod divide;
pub(crate) mod document_memo;
mod ext_gstate;
pub mod first_look;
mod font;
pub mod grammar;
mod guidelines;
mod icc_spaces;
mod image;
pub mod ledger;
mod list_budget;
mod marked;
mod markless;
mod named_spaces;
mod overlap;
mod overprint;
mod path;
mod pattern;
pub mod placed_pictures;
pub mod reader;
mod report;
mod resident;
mod resources;
mod run;
mod skipped;
pub mod survey;
mod text;
mod transparency;
mod xobject;

pub use content_index::ContentIndex;
pub use document_memo::{DocumentMemoReport, MEMO_BUDGET};
pub use font::{FONT_BUDGET, FontCache, FontCacheReport};
pub use ledger::Ledger;
pub use list_budget::{ListBound, MAX_LIST_BYTES};
pub use placed_pictures::{PlacedPictures, place_pictures};
pub use report::{
    AfterDrawing, AnnotationMarks, ArtifactSource, ArtifactSpan, ContentStream, DamagedStream,
    FormEntryRefusal, Interpretation, MarkedSpan, ObjectItem, ObjectSpan, Placed, Presence,
    Shortfall, StreamSyntaxFault, UnnamedCodes, Unsupported, leaves_content_out, named_sequences,
};
pub use resident::{RESIDENT_BYTES, RESIDENT_HEADROOM, ResidentLines};
pub use survey::Survey;

/// Deepest nesting of `q`/`Q` that will be tracked.
///
/// Legitimate content nests a few levels. A stream with thousands of unmatched `q`
/// operators is either broken or hostile, and each level costs a saved state — the whole
/// `GraphicsState`, including `Stroke::dash_array`, which a content stream can make large.
///
/// **ISO 32000-2 §C.2's Table C.1 is the only place the standard prints a figure for this**,
/// and it is the reason 256 rather than an argument about what looks generous. The *Nested
/// objects* row anticipates the bound —
///
/// > However PDF processors may implement recursive algorithms which may cause issues for
/// > excessively nested constructs.
///
/// — and its NOTE says how deep a writer could rely on:
///
/// > In previous versions of PDF, a maximum depth of graphics state nesting by q and Q
/// > operators was 28.
///
/// Annex C is informative, so neither sentence binds; what they settle is that 256 is nine
/// times the standard's own figure. **One document of the 65 944 crawled ones reaches this
/// bound and it wants 337** — twelve times that figure — which is why the number stays rather
/// than moving to admit one file. ADR 0271, `tests/hostile_budgets.rs`.
const MAX_STATE_DEPTH: usize = 256;

/// Most objects the operands before one operator may hold, an array's elements each counted,
/// before the rest are refused.
///
/// Every operator in the specification takes at most six operands except `TJ` and `d`, which
/// take arrays, and the lexer keeps an array's elements as the objects they are. §7.3.6 sets an
/// array no length, and Annex C's "Size of arrays" row is informative and names no figure, so a
/// `TJ` array — one element per text run and one per adjustment between them — is as long as its
/// producer wrote it: a whole paragraph set as one array runs past ten thousand.
///
/// **The bound counts objects, not operands, because objects are what a hostile stream makes an
/// operator allocate**: an array counted as one operand would need a second bound on its
/// elements, which would be this one. 65 536 objects are a few megabytes, and it is also how far
/// an array a damaged stream never closed is believed (ADRs 3267, 3380).
const MAX_OPERANDS: usize = 1 << 16;

/// Deepest nesting of content streams — of every kind §7.8.2 names, not only forms.
///
/// A form may draw another form, a Type 3 glyph description may show another Type 3 glyph, a
/// tiling cell may fill with another pattern, a soft mask's group may set another mask, and
/// any of them may reach any other. Each is one more frame of [`Interpreter::run`] on the
/// thread drawing the page, and a thread has a fixed stack — so this is a bound on **stack**,
/// asked in `run` itself (ADR 0793), and a nested
/// stream of any kind counts one against it. The name keeps the word the reports and the
/// surveys have counted by since the bound existed; what it bounds is §7.8.2's whole list.
///
/// **What one level costs is measured, not assumed** — `examples/form_depth_cost`, which
/// bisects the smallest thread stack a chain of a given depth draws on and takes the difference
/// of two depths, in a child process per probe because an overflow is an abort. Under
/// `[profile.release]` a level is about **4 KiB** for a plain form, **5 KiB** for a
/// transparency group, **9 KiB** for a Type 3 glyph description and **4 KiB** for a tiling
/// cell, with about 30 KiB under the chain for the page and `interpret` itself; under the
/// `[profile.dev]` the tests run in they are 3.4, 4.8 and 4.8 KiB — smaller, because
/// `opt-level = 1` inlines less into `run_reader`'s frame — and ADR 0793 has both tables.
/// Sixty-four levels of the costliest kind are therefore well under a mebibyte, which is
/// under half of the 2 MiB a thread this tree never sizes gets by default — the viewer's
/// render thread, the confined worker's rayon pool and a test harness thread alike — and the
/// rest of that stack is what the rasteriser needs after `interpret` returns. That is the
/// whole argument for the value: it is what the smallest stack that runs this code affords,
/// with a margin.
///
/// **Sixteen was not that.** It was written as a cycle guard and argued from a population: every
/// document of the `SafeDocs` crawl's 65 944 and the Tika Mozilla tracker's 6835 that reached it
/// was a form drawing itself, because each still reached the bound lifted to 256 (ADR 0271).
/// Sixteen GHOSTSCRIPT-tracker witnesses hold two finite nestings — pdftk's stamps at 17–32 forms
/// deep and Aspose.Pdf's at 33–64, both drawn blank at sixteen — and the experiment behind the rest
/// had measured the instrument (ADR 0793): a tiling cell was run at a fixed depth of *one below the
/// bound*, so a cell holding two levels of forms reported the bound at sixteen, at 256 and at any
/// value, and **twenty-five of the twenty-seven witnesses draw whole at 64 reporting nothing**. ISO
/// 32000-2 forbids neither a deep nesting nor a cycle: §C.2's Table C.1 lists `XObject`s in its
/// *Nested objects* row and says only that "PDF processors may implement recursive algorithms which
/// may cause issues for excessively nested constructs", and §9.6.4 (Errata Collection 3, Issue
/// #111) makes a glyph description that "refers to itself directly or indirectly"
/// implementation-dependent. So a cycle and a deep nesting are the same thing to this bound — a
/// chain of frames — and what tells them apart is only that a cycle reaches any bound at all.
///
/// **A stream that comes back as it was begun is cut there and not here** ([`closed_chain`], ADR
/// 10506). Identity alone does not say so, because a stream inside itself is not always infinite:
/// what a form invokes depends on the state it inherits — the font in force, a fill that is a
/// pattern whose cell draws the same form in a flat colour — so a re-entry refused by name would
/// refuse finite files (ADR 0793). The one stream refused by name alone is a Type 3 glyph
/// description, because §9.6.4 makes every such case implementation-dependent whether or not it
/// would end (ADR 1792, `Interpreter::descriptions_running`). What reaches this bound is a chain
/// of distinct streams, `LimitReached`, or one whose stream came back in a new state every time,
/// `Unsupported::NestingCycle`; one that forks at every round is ended by the page's count of
/// rounds first. `examples/nesting_census` counts the
/// two over a population, and that census is what says the value cuts no finite chain the
/// population holds (ADR 1411).
///
/// **The check is in `run` rather than at each call site** because a bound asked per call site
/// misses a route: a tiling cell run at a fixed depth of one below the bound lets a pattern
/// whose cell fills with itself, a form filling with a pattern whose cell draws the form, or a
/// `d0` glyph doing the same through a pattern, recurse until the stack aborts the process —
/// three seven-object files, each a `fatal runtime error: stack overflow`, all three held by
/// `tests/hostile_budgets.rs`. One counter in one place bounds every route (ADR 0793).
pub(crate) const MAX_FORM_DEPTH: usize = 64;

/// The nested content streams a host with no person to stop a run allows one page by default —
/// `pdf_transform::Budget`'s, and through it `pdf-vfs`'s — before the page is refused by
/// [`Unsupported::FormEntryAllowance`].
///
/// Not a bound this crate asks of anyone: the interactive viewer states no allowance and ADR 1809
/// holds there. The figure is the corpora's largest honest count on any page, measured by
/// `examples/form_entry_census`, with the headroom ADR 6709 states.
pub const HEADLESS_FORM_ENTRIES: u64 = 1_000_000;

/// Deepest nesting of soft-mask groups.
///
/// A mask's group is a content stream like any other, so it may set a soft mask of its own
/// — including, in a file that is broken or hostile, one whose `/G` is the group being
/// evaluated. That is a cycle the document controls, and this is what makes it terminate.
/// Four levels is far past anything a producer writes and cheap to allow: each level costs
/// a whole group's commands.
const MAX_SOFT_MASK_DEPTH: usize = 4;

/// One level of PDF graphics state.
#[derive(Debug, Clone)]
struct GraphicsState {
    transform: Transform,
    clip: Option<ClipId>,
    /// The current soft mask, or `None` for §11.6.4.3's implicit 1.0 everywhere.
    ///
    /// Set by `gs` and, like every other parameter here, saved and restored by `q`/`Q`.
    /// It is one identifier rather than the mask itself because a mask's group is a whole
    /// command list and the same mask commonly applies to every object on a page.
    soft_mask: Option<SoftMaskId>,
    fill: Color,
    /// Resolved RGB/ICC sources survive selection; §11.7.5.3 uses current paint parameters.
    fill_source: Option<colour::SolidSource>,
    /// An uncoloured cell retains its selected source across nested target changes.
    pattern_tint: Option<Rc<pattern::TintBinding>>,
    /// The stroking source, saved with the colour by `q`/`Q`.
    stroke_source: Option<colour::SolidSource>,
    /// The pattern set as the fill colour, if the fill space is `/Pattern`.
    fill_pattern: Option<PatternPaint>,
    /// As above, for stroking.
    stroke_pattern: Option<PatternPaint>,
    stroke_colour: Color,
    stroke: Stroke,
    blend: BlendMode,
    fill_alpha: f32,
    stroke_alpha: f32,
    /// Table 57's `/UseBlackPtComp`, which says whether black point compensation applies to
    /// CIE-based conversions.
    ///
    /// ISO 32000-2 §8.6.5.9. `Default` is the initial value and leaves the choice to the
    /// processor; this one compensates, which is what makes blacks black. Read through
    /// [`GraphicsState::black_point_under`] rather than directly, because the rendering intent can
    /// override it.
    use_black_pt_comp: BlackPoint,
    /// Table 57's `/BG`, `/BG2`, `/UCR` and `/UCR2` — §10.4.2.4's black-generation and
    /// undercolour-removal functions — where this state states one.
    ///
    /// ISO 32000-2 §11.7.5.3 scopes what they do: the pair in force here is the pair used to
    /// convert a `DeviceRGB` colour painted into a group whose colour space is `DeviceCMYK`, and
    /// nothing else on the page changes. `None` is the initial value and what `/BG2 /Default`
    /// and `/UCR2 /Default` restore between them — the functions "in effect at the start of the
    /// page", which is this device's own conversion (ADR 1207).
    ///
    /// Saved and restored by `q`/`Q` like every other parameter here, which is why it is a field
    /// of this state rather than of the interpreter, and a parameter is not monotone for the page.
    black_generation: Option<Arc<BlackGeneration>>,
    /// The rendering intent parameter, set by `ri` and by `/RI` (§8.6.5.8).
    ///
    /// §8.4.1 Table 51 states the initial value, and it is not the absent answer a `bool` would
    /// have given: an object painted before any `ri` has an intent, and it is a named one.
    ///
    /// > Initial value: RelativeColorimetric .
    intent: Intent,
    /// The current fill colour space, which decides how `sc`/`scn` operands are read.
    fill_space: ColourSpace,
    /// As above, for stroking.
    stroke_space: ColourSpace,
    /// §10.5's transfer function, where an `/ExtGState` sets one — by either of the clause's
    /// two routes, which is what [`TransferState`] holds apart and composes.
    ///
    /// Empty is the initial value and what `/Identity`, `/TR2`'s `/Default` and `/HT`'s `/Default`
    /// restore between them. Saved and restored by `q`/`Q` like every other parameter here, and
    /// inherited by a form `XObject` and by a tiling pattern's replay, which is what §8.4's
    /// "graphics state" means.
    ///
    /// **This is what the file states, not what a mark is painted with.** §11.7.5.2 chooses
    /// between it and the page's default per point, and [`Interpreter::transfer_for_mark`] is the
    /// single place that asks — every other reader of this field takes the answer from there.
    transfer: TransferState,
    /// Table 57's `/SM`, §10.7.3's smoothness tolerance, if the file states one.
    ///
    /// `None` is the initial value in the sense that matters: no document has asked for
    /// anything, so this device's own resolution stands. See `Ramp::resolution_for`.
    smoothness: Option<f32>,
    /// Table 57's `/OP`, the overprint parameter for **stroking** operations (§8.6.7, §8.4.5).
    ///
    /// Table 57 gives the two entries a precedence rather than one meaning each: an `/OP`
    /// entry sets both parameters unless the same dictionary also carries `/op`, in which case
    /// `/OP` sets only the stroking one. See [`Interpreter::apply_ext_gstate`], which reads the
    /// pair together for that reason.
    ///
    /// Initially `false`, which §8.6.7 calls "the default value". What it decides is
    /// [`Interpreter::overprint_blend`], and only inside a transparency group compositing in
    /// four components; outside one this device's three additive colourants make §8.6.7's
    /// NOTE 1 the answer and the flag changes no pixel. ADR 1157.
    overprint_stroking: bool,
    /// Table 57's `/op`, the overprint parameter for every other painting operation.
    ///
    /// Absent, it takes `/OP`'s value where the same dictionary states one (Table 57, §8.4.5).
    overprint_filling: bool,
    /// Table 57's `/OPM`, §8.6.7's overprint mode.
    ///
    /// Only the value 1 changes anything — "\[w]hen the overprint mode is 1 (also called
    /// non-zero overprint mode), a tint value of 0.0 for a source colour component shall leave
    /// the corresponding component of the previously painted colour unchanged" — and it
    /// "shall have an effect only when the overprint parameter is true". Initially 0.
    overprint_mode: i64,
    /// The four tints the file stated for the current **fill** colour, where it stated them
    /// in `DeviceCMYK` directly or in a four-component `ICCBased` space a press may be of.
    ///
    /// §8.6.7 puts the zero test on "the tint value defined within the PDF file, before
    /// quantisation into a device tint value for the output device", so the numbers the
    /// operator carried are kept beside the colour they resolved to. `None` wherever Table
    /// 146's first row cannot apply — any other source space, a pattern, or an image's or a
    /// shading's colours, which §8.6.7 excludes outright. Whether an `ICCBased` colour's
    /// tints apply is the press's question, asked when it is painted ([`ProcessTints::on`],
    /// §8.6.5.7). See [`Interpreter::overprint_blend`].
    fill_tints: Option<ProcessTints>,
    /// As above, for stroking.
    stroke_tints: Option<ProcessTints>,
    /// §11.6.4.3's `/AIS`, Table 57's alpha source flag: whether the soft mask and the two
    /// alpha constants state *shape* rather than opacity.
    ///
    /// A graphics state parameter like any other in this struct — set by `gs`, saved and
    /// restored by `q`/`Q` — and carried here so that [`Interpreter::readings`] can be
    /// seeded with the value actually in force when a group's content starts, rather than
    /// with the whole page's history. Initially `false` (§8.4.1 Table 51 — the alpha source is a
    /// *device-independent* parameter, ADR 0849).
    alpha_is_shape: bool,
    /// Text state, which `q`/`Q` saves and restores along with everything else.
    text: TextState,
}

/// The text-related part of the graphics state.
///
/// Separate from [`TextObject`], which the specification resets at every `BT` and which
/// therefore does not survive `q`/`Q`.
///
/// [`TextObject`]: text::TextObject
#[derive(Debug, Clone)]
struct TextState {
    /// The resource name of the current font, and the font itself once loaded.
    font: Option<Font>,
    /// The `/Font` resource name `Tf` last selected, for a report that has to name it.
    font_name: String,
    /// Which font of the file [`Self::font`] is, which its resource name does not say: §7.8.3
    /// scopes the name to the dictionary that defines it.
    font_origin: FontOrigin,
    /// The font the last `Tf` named, as its resource dictionary holds it — kept only while a
    /// [`Survey`] is being made, so that a show is filed under the dictionary rather than under
    /// the loaded program, which knows no object. `None` costs every other reading one word per
    /// saved state.
    surveyed_font: Option<Arc<survey::SurveyedFont>>,
    /// The report a show owes where the font last selected reaches no font dictionary.
    ///
    /// Set beside [`Self::font`] by `Tf` and by Table 57's `/Font`, and said by the first show that
    /// draws nothing for it, since selecting a font marks nothing (`doc/adr/2550`).
    owed_font_report: Option<String>,
    /// Font size, in unscaled text-space units.
    size: f32,
    /// Character spacing, added to every glyph's advance.
    char_spacing: f32,
    /// Word spacing, added to the advance of a single-byte code 32.
    word_spacing: f32,
    /// Horizontal scaling, as a factor rather than the percentage the operator takes.
    horizontal_scale: f32,
    /// Leading, the vertical distance `T*` moves.
    leading: f32,
    /// Rise, which lifts the baseline for superscripts.
    rise: f32,
    /// Rendering mode: whether glyphs are filled, stroked, both, or invisible.
    render_mode: i64,
    /// `Tk`, text knockout: whether a text object composites as one knockout group.
    ///
    /// ISO 32000-2 §9.3.8, and Table 102's ninth text state parameter. It is the only one
    /// with no operator — "it may be set only through the TK entry in a graphics state
    /// parameter dictionary by using the gs operator" — and the only one this tree does not
    /// implement. It is carried anyway, because its *value* decides whether the gap can be
    /// seen: `false` asks for exactly what we do, and `true`, which is the initial value,
    /// asks for §11.4.6's knockout compositing, which we do not have.
    knockout: bool,
}

impl TextState {
    /// Whether ISO 32000-2 §9.3.6's rendering mode puts no ink on the page: 3, and 7, which only clips.
    const fn paints_nothing(&self) -> bool {
        matches!(self.render_mode, 3 | 7)
    }

    /// Whether text shown under the two is the same text: the font and Table 102's parameters.
    #[expect(
        clippy::float_cmp,
        reason = "a parameter set to the same number is the same, and one a rounding apart is another state"
    )]
    fn sets_as(&self, other: &Self) -> bool {
        self.font_origin == other.font_origin
            && self.size == other.size
            && self.char_spacing == other.char_spacing
            && self.word_spacing == other.word_spacing
            && self.horizontal_scale == other.horizontal_scale
            && self.leading == other.leading
            && self.rise == other.rise
            && self.render_mode == other.render_mode
            && self.knockout == other.knockout
    }
}

impl Default for TextState {
    fn default() -> Self {
        Self {
            font: None,
            font_name: String::new(),
            font_origin: FontOrigin::default(),
            surveyed_font: None,
            owed_font_report: None,
            size: 0.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
            render_mode: 0,
            // §9.3.8: "Its initial value shall be true."
            knockout: true,
        }
    }
}

impl GraphicsState {
    /// The initial state defined by ISO 32000-2 §8.4.
    fn initial(base: Transform) -> Self {
        Self {
            transform: base,
            clip: None,
            soft_mask: None,
            transfer: TransferState::default(),
            smoothness: None,
            alpha_is_shape: false,
            overprint_stroking: false,
            overprint_filling: false,
            overprint_mode: 0,
            fill_tints: None,
            stroke_tints: None,
            fill: Color::BLACK,
            fill_pattern: None,
            stroke_pattern: None,
            stroke_colour: Color::BLACK,
            fill_source: None,
            pattern_tint: None,
            stroke_source: None,
            stroke: Stroke::default(),
            blend: BlendMode::Normal,
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            use_black_pt_comp: BlackPoint::Default,
            black_generation: None,
            intent: Intent::Relative,
            fill_space: ColourSpace::Gray,
            stroke_space: ColourSpace::Gray,
            text: TextState::default(),
        }
    }

    /// How an object painted now converts its colours: §8.6.5.8's intent and §8.6.5.9's black
    /// point compensation.
    ///
    /// The intent decides both halves. It selects which of an ICC profile's "to CIE" transforms
    /// the colour goes through — `crate::icc::A2b`, and `Intent::a2b` is the mapping — and it
    /// can force the compensation off, which the clause states over the object rather than over
    /// the entry:
    ///
    /// > If the current render intent of an object is AbsColorimetric then the value of
    /// > UseBlackPtComp shall be treated as OFF .
    ///
    /// So it is asked here, where an object's colour is converted, rather than performed as an
    /// assignment when either parameter is set. **The difference is two orderings**, and one
    /// shared field gets both wrong: a `ri` naming any other intent would reset an explicit
    /// `/UseBlackPtComp OFF` back to compensating, and a `/UseBlackPtComp ON` set *after* an
    /// absolute intent would compensate although the intent still in force says it shall not.
    fn rendering(&self) -> Rendering {
        self.rendering_under(self.intent)
    }

    /// As [`GraphicsState::rendering`], for an object that states an intent of its own.
    ///
    /// The clause says *the current render intent of an object*, and §8.6.5.8 gives an object
    /// three routes to one: the `ri` operator, an `/ExtGState`'s `/RI`, and §8.9.5.1 Table 87's
    /// `/Intent`, which is an image's own. Only the third can differ from the state's, which is
    /// why this takes the intent as an argument rather than reading it.
    fn rendering_under(&self, intent: Intent) -> Rendering {
        Rendering::new(intent.a2b(), self.black_point_under(intent).applies())
    }

    /// ISO 32000-2 §10.4.2.4's pair this state states, if it states one.
    ///
    /// §11.7.5.3 asks for the pair "in effect in the graphics state at the time of the painting
    /// operation", which is this field read at the moment a colour is converted — the same
    /// moment, and for the same reason, as [`GraphicsState::rendering`].
    fn black_generation(&self) -> Option<&BlackGeneration> {
        self.black_generation.as_deref()
    }

    /// Whether §8.6.5.9's black point compensation applies under `intent`.
    fn black_point_under(&self, intent: Intent) -> BlackPoint {
        if intent == Intent::Absolute {
            // Absolute colorimetry reproduces the source's measured colours, including its own
            // paper white and black; compensating for the black point would defeat that.
            return BlackPoint::Off;
        }
        self.use_black_pt_comp
    }

    /// Returns the fill colour with the constant alpha applied.
    ///
    /// The cached fill's opacity for marks-only predicates, with the constant alpha applied.
    /// Painting resolves source components through `Interpreter::solid_colour` instead:
    /// RGB conversion can change colour after selection, but its opacity remains one.
    fn solid_fill(&self) -> Paint {
        // §10.5's transfer function is not applied here and reaches no colour in this tree:
        // §11.7.5.3's NOTE says its values "are used only when all colour compositing has been
        // completed and rasterization is being performed", so the function rides on the mark
        // into §11.7.5.2's channel and a backend maps the finished pixel (ADR 1148, ADR 1266).
        Paint::Solid(Color {
            a: self.fill.a * self.fill_alpha,
            ..self.fill
        })
    }

    /// Whether a non-stroking mark under this state puts anything on the page.
    ///
    /// §11.6.2's and §11.7.4.4's reports both need this and neither needs a *paint*, which is
    /// why it is asked here rather than through [`Interpreter::fill_paint`]: building one now
    /// would resolve a shading pattern's colours for a question whose answer is yes for every
    /// pattern there is. A shading marks where its own colours say — where it does not is the
    /// rasteriser's question, not a report's — and a tiling pattern is a cell replayed across
    /// the area, which marks whatever the cell marks.
    /// `None` for the transfer function: §10.5 gives "\[e]ach colour component … its own separate
    /// transfer function" and touches no alpha, and [`path::marks`] asks about alpha alone — so
    /// the answer is the same whichever function §11.7.5.2 turns out to choose for the mark, and
    /// resolving that here would ask the question twice.
    fn fill_marks(&self) -> bool {
        self.fill_pattern.is_some() || path::marks(&self.solid_fill())
    }

    /// As [`GraphicsState::fill_marks`], for a stroking mark.
    fn stroke_marks(&self) -> bool {
        self.stroke_pattern.is_some() || path::marks(&self.solid_stroke())
    }

    /// Whether painting under this state composites with what is already on the page.
    ///
    /// Opaque paint under the Normal blend mode overwrites what it covers, so every model of
    /// how overlapping parts combine gives the same pixels and a report about them would name
    /// pages that cannot differ. Both §9.3.8's text knockout and §11.6.2's one-object rule
    /// hang off this question — see [`Unsupported::TextKnockout`] and
    /// [`Unsupported::CompositedInParts`] — and asking it in one place keeps the two reports
    /// from drifting into different definitions of the same word.
    fn paint_composites(&self) -> bool {
        self.fill_alpha < 1.0 || self.stroke_alpha < 1.0 || self.blend != BlendMode::Normal
    }

    /// This state with §11.6.4.4's two alpha constants at 1.0.
    ///
    /// ISO 32000-2 §11.7.4.4's first bullet paints the parts of its implicit group "with an
    /// alpha value of 1.0" and composites the group "using the originally specified alpha",
    /// so the constants are lifted off the parts and on to the group — and that has to happen
    /// before the parts are painted, because a paint carries the constant inside its colour
    /// (`Interpreter::fill_paint`, and `Shading::with_alpha` for a shading pattern). The
    /// soft mask stays: the bullet's nouns are the alpha *constants*, and §11.7.4.4's second
    /// bullet spends them the same way (ADR 1170).
    fn with_opaque_constants(&self) -> Self {
        Self {
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            ..self.clone()
        }
    }

    /// The cached stroke's opacity for marks-only predicates, as [`GraphicsState::solid_fill`].
    fn solid_stroke(&self) -> Paint {
        Paint::Solid(Color {
            a: self.stroke_colour.a * self.stroke_alpha,
            ..self.stroke_colour
        })
    }
}

/// The profile identity (`crate::icc::Profile::identity`) of the press §11.4.7's page group
/// composites `page` in, or `None` where it composites in no profile's press: the device's
/// components, ADR 0263's assumed inks, `DeviceCMYK` inks of its own, or four components this page
/// cannot be drawn in.
///
/// The same `page_press` the interpretation asks, under a press budget of the same size, so the
/// two agree about which press a page is drawn in (ADR 9142) — under the same `state`, whose
/// [`crate::view::ViewState::output_device`] decides a page that states no space (ADR 9174).
/// Off every launch path: a print asks it once a page.
pub(crate) fn page_group_press(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
) -> Option<u128> {
    let presses = crate::colour::Presses::within(MAX_LIST_BYTES);
    match page_press(
        document,
        page,
        &presses,
        state.output_device() == crate::view::OutputDevice::IntentPress,
    ) {
        PagePress::In(press) => match press.identity() {
            crate::colour::PressIdentity::Profile(identity, _) => Some(identity),
            crate::colour::PressIdentity::Assumed | crate::colour::PressIdentity::DeviceInk => None,
        },
        PagePress::Device | PagePress::Beyond(_) => None,
    }
}

/// Interprets a page's content into a display list.
///
/// The returned list is in PDF user space with the page's crop box at the origin, so a
/// backend applies only the device transform. Page rotation is folded in here, because it
/// is a property of the page rather than of the device.
#[must_use]
pub fn interpret(document: &Document, page: &Page) -> Interpretation {
    interpret_with(document, page, &crate::view::ViewState::of(document))
}

/// Interprets a page against a viewer state §12.6.4's actions have moved.
///
/// The same as [`interpret`] except that the optional content groups' states and the
/// annotations' Hidden flags come from `state` rather than from the file alone — which is
/// what §12.6.4.13 and §12.6.4.11 change, and what §8.11.4.5 says a manual change does:
/// "Manual changes shall override the states that were set automatically."
///
/// [`interpret`] is this function with the state the document opens in, so the two cannot
/// diverge and a caller that never performs an action pays nothing but one struct.
#[must_use]
pub fn interpret_with(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
) -> Interpretation {
    interpret_with_fonts(document, page, state, &FontCache::new())
}

/// Interprets a page, reusing the fonts an earlier interpretation of the same document loaded.
///
/// The same as [`interpret_with`] except that §9.6's font loading may be answered out of
/// `fonts` and adds to it. **The `Interpretation` is the same one either way**, and that is a
/// property to state rather than a hope: a loaded font is a pure function of the document and
/// the font dictionary, an [`ObjectId`] names one dictionary in one file,
/// and [`FontCache`] refuses to answer for a document other than the one it was filled from.
/// `content::tests::a_kept_font_changes_what_a_page_costs_and_not_what_it_says` is what checks
/// it, over the corpus's multi-page documents, against the planted defect it would take to
/// break it.
///
/// [`interpret_with`] is this function with a cache of its own, which is why §11.4.7's
/// subtractive pair below shares one: the two runs of one page load one set of fonts between
/// them rather than two. ADR 0710 has the measurements.
#[must_use]
pub fn interpret_with_fonts(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
) -> Interpretation {
    interpret_importing(document, page, state, fonts, &Supply::NONE)
}

/// Interprets a page against the target documents a host has supplied (ISO 32000-2 §8.10.4).
///
/// The same as [`interpret_with_fonts`] except that a form `XObject` carrying Table 95's `/Ref`
/// draws the *referenced page* wherever `references` holds the file §14.4's identifier names, and
/// §8.10.4.1's proxy wherever it does not. [`interpret_with_fonts`] is this function with
/// [`Supply::NONE`], which is what every caller that has not been given target documents passes —
/// so the two cannot diverge and a host that supplies nothing pays one `is_empty` per `/Ref`.
///
/// **Why the documents come from a caller**: `CLAUDE.md` principle 3 gives this crate no
/// filesystem, and [`crate::file_spec`] is where that is argued. Table 95's `/F` is read and never
/// opened; what decides which supplied file a reference names is §14.4's identifier, which is the
/// match that clause itself states. [`crate::reference`] has the whole argument and ADR 1101 the
/// decision.
#[must_use]
pub fn interpret_importing(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
    references: &Supply,
) -> Interpretation {
    interpreted(
        document,
        page,
        state,
        fonts,
        references,
        Keep::Nothing,
        None,
    )
    .0
}

/// Interprets a page for what ISO 14289's content rules read of it: a [`Survey`] of how each
/// mark stood towards the structure tree and which strings each font showed.
///
/// The page is interpreted as [`interpret_ledgered`] interprets it, and what is drawn is
/// discarded: the survey is filled where the interpreter has already produced each fact, so it
/// reads the content streams exactly as the renderer does and is never a second reading of
/// them (ADR 4685). Nothing on the open path asks for one; `crate::pdfua::check`, which every
/// writer runs on what it writes, is the caller.
#[must_use]
pub fn survey(document: &Document, page: &Page) -> Survey {
    let ledger = std::cell::RefCell::new(Ledger::surveying());
    let (drawn, _) = interpreted(
        document,
        page,
        &unwatched(document),
        &FontCache::new(),
        &Supply::NONE,
        Keep::Nothing,
        Some(&ledger),
    );
    // not a repair: the ledger was made by `Ledger::surveying`, so it holds a survey; no value the
    // file states is defaulted.
    let mut survey = ledger.into_inner().into_survey().unwrap_or_default();
    if drawn.past_form_entry_allowance().is_some() {
        survey.stopped_short();
    }
    survey
}

/// The state of the document as its file opens it, with the allowance of nested content streams a
/// reader nobody watches states ([`HEADLESS_FORM_ENTRIES`], ADR 6709).
fn unwatched(document: &Document) -> crate::view::ViewState {
    let mut state = crate::view::ViewState::of(document);
    state.set_form_entry_allowance(Some(HEADLESS_FORM_ENTRIES));
    state
}

/// Interprets a page as [`interpret`] does, for a caller with no person to stop a page that fans
/// out: a page past [`HEADLESS_FORM_ENTRIES`] nested content streams is refused and not handed back
/// short, which a caller comparing or writing it would take for the page (ADR 10507).
///
/// # Errors
///
/// The refusal, whose sentence names the allowance and how many streams the page had entered.
pub fn interpret_unwatched(
    document: &Document,
    page: &Page,
) -> Result<Interpretation, FormEntryRefusal> {
    let read = interpret_with(document, page, &unwatched(document));
    match read.past_form_entry_allowance() {
        Some(refusal) => Err(refusal),
        None => Ok(read),
    }
}

/// Interprets a page and hands back every named resource its content selected.
///
/// The same [`Interpretation`] [`interpret`] produces — the ledger changes nothing the
/// interpreter does, only what it remembers — beside a [`Ledger`] of §7.8.3's lookups: which
/// entry each `Tf`, `Do`, `gs`, `cs`, `scn`, `sh` and `BDC` found in the resource dictionary in
/// force, under which nested stream. `pdf-archive`'s cross-check test is the caller, and
/// [`ledger`] says what the ledger is and is not.
///
/// **A ledger reads every form at every placement**, because a form left unread selects nothing
/// (ADR 1055), so a page that fans out has none of the short ways through it that a page only drawn
/// has. No caller has a person watching either, so the reading is under [`HEADLESS_FORM_ENTRIES`]:
/// one past it reports [`Unsupported::FormEntryAllowance`], and its caller refuses the page (ADR
/// 10507).
#[must_use]
pub fn interpret_ledgered(document: &Document, page: &Page) -> (Interpretation, Ledger) {
    let ledger = std::cell::RefCell::new(Ledger::new());
    let (interpretation, _) = interpreted(
        document,
        page,
        &unwatched(document),
        &FontCache::new(),
        &Supply::NONE,
        Keep::Nothing,
        Some(&ledger),
    );
    (interpretation, ledger.into_inner())
}

/// Interprets a page and keeps what re-running §12.5.3's annotation pass would need.
///
/// The same [`Interpretation`] [`interpret_with_fonts`] produces, plus — for a page that carries
/// an annotation whose placement §12.5.3 makes a function of the magnification — a
/// [`Replacement`] that [`replace`] turns into the same page at another magnification without
/// reading a byte of its content stream again. `None` is a page the clause has nothing to say
/// about, and a caller that gets one re-interprets or does nothing at all.
///
/// **The replacement is against what the content half reads of this `state`**, and that is a
/// precondition rather than a courtesy: §8.11's optional content, the output's purpose and what
/// else [`Reach::reaches_content`](crate::view::Reach::reaches_content) speaks for are baked into
/// what this carries. A caller that changes any of those throws the replacement away and
/// interprets again (`viewer_core::Open::stale`); the magnification and everything that is said of
/// an annotation — a field's value, §12.5.5's appearance under the pointer — may move under it.
///
/// [`interpret_with_fonts`] is this function with the replacement dropped, so the two cannot
/// diverge.
#[must_use]
pub fn interpret_replaceable(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
    references: &Supply,
) -> (Interpretation, Option<Replacement>) {
    interpreted(
        document,
        page,
        state,
        fonts,
        references,
        Keep::Replacement,
        None,
    )
}

/// [`interpret_replaceable`] for a page a person is working in: the content half is kept whether or
/// not the magnification moves an annotation, so that a letter typed into a field is one more run
/// of the annotation pass and no reading of the page (ADR 11264).
///
/// `None` for a page whose seam cannot be kept: one §11.4.7 draws in planes, which is several
/// interpretations put together, and one §8.7.3.1's tiling makes a function of the magnification.
///
/// It costs a second copy of the page's list for as long as the replacement is held, which is why
/// it is asked for only once somebody has changed something on the page.
#[must_use]
pub fn interpret_keeping_content(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
    references: &Supply,
) -> (Interpretation, Option<Replacement>) {
    interpreted(
        document,
        page,
        state,
        fonts,
        references,
        Keep::Content,
        None,
    )
}

/// Runs §12.5.3's annotation pass again, over the content half a [`Replacement`] kept.
///
/// The page's content stream is not read: `draw_annotations` runs last, so everything it
/// contributes is a tail on every one of the interpreter's accumulators, and this restores the
/// state at that seam and runs the tail against `state`. The result is the
/// [`Interpretation`] a whole re-interpretation would have produced —
/// `a_replaced_page_is_the_page_it_would_have_been_interpreted_as` checks that field by field
/// over every corpus page the clause is about.
///
/// `state` must be one whose content half reads as that of the one the replacement was made
/// against; see [`interpret_replaceable`].
#[must_use]
pub fn replace(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
    references: &Supply,
    replacement: &Replacement,
) -> Interpretation {
    let (mut interpretation, watched) = crate::function::watching(|| {
        let mut interpreter = Interpreter::for_page(
            document,
            page,
            state,
            replacement.checkpoint.compositing.clone(),
            &replacement.presses,
            fonts,
            references,
            None,
        );
        interpreter.restore(replacement.checkpoint.clone());
        let mut interpretation = complete(document, page, base_transform(page), interpreter).0;
        // The separation `interpreted` makes beside a page drawn in one or three components, made
        // again: it is a whole interpretation per plane and holds no seam of its own (ADRs 1311,
        // 1329).
        if state.separation_simulation() {
            let separated = separate_drawn(
                document,
                page,
                state,
                &replacement.checkpoint.compositing,
                &replacement.presses,
                fonts,
                references,
                None,
            );
            draw_separated(&mut interpretation, separated);
        }
        interpretation
    });
    report_function_faults(&mut interpretation, &replacement.functions);
    report_function_faults(&mut interpretation, &watched);
    interpretation.functions = replacement.functions.joined(&watched);
    interpretation
}

/// Whether an interpretation is asked to keep what [`replace`] would need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keep {
    /// Nothing: the caller will interpret the page again if it needs it again.
    Nothing,
    /// The content half, where §12.5.3 makes this page's placement depend on the magnification.
    Replacement,
    /// The content half of any page: a person is changing what its annotations draw.
    Content,
}

impl Keep {
    /// Whether the content half is kept before the annotations are drawn, on a page `any_no_zoom`
    /// says has one the magnification moves.
    fn asks_for_the_seam(self, any_no_zoom: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Nothing => false,
            Self::Replacement => any_no_zoom(),
            Self::Content => true,
        }
    }

    /// Whether what was kept beside `interpretation` has a use, now that the annotations are drawn.
    const fn is_worth_it(self, interpretation: &Interpretation) -> bool {
        match self {
            Self::Nothing => false,
            Self::Replacement => interpretation.view_dependent,
            Self::Content => true,
        }
    }
}

/// What [`replace`] needs to put §12.5.3's annotations somewhere else on an already-interpreted
/// page.
///
/// Opaque on purpose: what it holds is decided by the compiler rather than by an interface, and
/// naming a field here would be a second place for that decision to live. `doc/todo/46` has the
/// two constructions this is the cheaper of, and ADR 0777 the measurement that chose it.
#[derive(Debug, Clone)]
pub struct Replacement {
    /// The interpreter's own accumulated state at the seam.
    checkpoint: Checkpoint,
    /// §11.4.7's press table, shared with the run that made this so that a press this page named
    /// is sampled once and charged once to the page's memory ([`crate::colour::PRESS_BYTES`])
    /// however many times the annotations are re-placed. ADR 0417 is why that budget is per
    /// interpretation.
    presses: Arc<crate::colour::Presses>,
    /// The type 4 functions the run that made this parsed. The checkpoint's graphics states
    /// carry some of them across the seam, and an evaluation [`replace`] makes of one is
    /// recorded on the same cell (ADR 2848).
    functions: crate::function::Watched,
}

/// One interpretation of a page, and the replacement it was asked to keep, with ISO 32000-2
/// §7.10.5.3's run-time errors said.
///
/// Every type 4 function the run parses is watched ([`crate::function::watching`]), and the
/// faults their evaluations recorded are asked once, after the whole page — §11.4.7's planes, the
/// annotations, the soft masks — has been drawn into the list (ADR 2848).
fn interpreted(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
    references: &Supply,
    keep: Keep,
    ledger: Option<&std::cell::RefCell<Ledger>>,
) -> (Interpretation, Option<Replacement>) {
    let ((mut interpretation, replacement), watched) = crate::function::watching(|| {
        interpreted_unwatched(document, page, state, fonts, references, keep, ledger)
    });
    report_function_faults(&mut interpretation, &watched);
    interpretation.functions = watched.clone();
    let replacement = replacement.map(|replacement| Replacement {
        functions: watched,
        ..replacement
    });
    (interpretation, replacement)
}

/// Says each of ISO 32000-2 §7.10.5.3's errors `watched`'s functions have met, once each.
///
/// Raised only on a recorded fault, which only the clause's three errors set (trap 11): a page
/// whose programs all ran as the clause allows says nothing here. A fault already said — by a
/// nested interpretation whose reports this one carries — is not said twice.
fn report_function_faults(interpretation: &mut Interpretation, watched: &crate::function::Watched) {
    let faults = watched.faults();
    if faults.is_empty() {
        return;
    }
    for fault in faults {
        let report = Unsupported::FunctionEvaluation { fault };
        if !interpretation.unsupported.contains(&report) {
            interpretation.unsupported.push(report);
        }
    }
    interpretation.unsupported.sort_unstable();
}

/// [`interpreted`]'s body: the page drawn, before its functions are asked.
fn interpreted_unwatched(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    fonts: &FontCache,
    references: &Supply,
    keep: Keep,
    ledger: Option<&std::cell::RefCell<Ledger>>,
) -> (Interpretation, Option<Replacement>) {
    // ISO 32000-2 §11.4.7 puts a colour space under the whole page — "[a]ll page-level
    // compositing shall be done in the default blending colour space of the page" — and where
    // that space is `DeviceCMYK` this tree draws the page in it rather than on the device's
    // three components. §11.3.4 makes the compositing formula per component, so four
    // components are three plus one: the page is interpreted twice, once carrying cyan,
    // magenta and yellow and once carrying black, and `pdf_render::blending` puts the two
    // rasters back together where the clause puts the conversion. ADR 0262.
    // One table for the whole interpretation, so that the two runs of the pair below name the
    // same press once between them and §11.7.2's refusal is a fact about this page rather than
    // about what the process opened before it. ADR 0417. Its presses are charged to the page's
    // memory bound, `MAX_LIST_BYTES`, which `list_past` also holds the list to (ADR 2532).
    let presses = Arc::new(crate::colour::Presses::within(MAX_LIST_BYTES));
    // **§11.4.7's pair is interpreted whole, every time, and that is the documented fallback.**
    // A page drawn in its own subtractive space is two interpretations of one content stream
    // merged by geometry digest, so the seam below is two seams and the merge is a third thing to
    // get right — and `examples/press_census` says how rare such a page is. So a page in this
    // branch keeps no replacement and a zoom of it re-interprets, at the price this branch
    // already pays twice over. `doc/todo/46` asked for this decision and for its cost in writing.
    if let PagePress::In(press) = page_press(
        document,
        page,
        &presses,
        state.output_device() == crate::view::OutputDevice::IntentPress,
    ) && let Some(separated) = in_planes(
        document, page, state, &press, &presses, fonts, references, ledger,
    ) {
        return (separated, None);
    }
    // §11.3.4's one-component case, and it is one interpretation rather than two: a page
    // whose group states `/DeviceGray`, `CalGray` or a one-component profile composites one
    // number per pixel, and a raster holding that number in each channel runs the clause's
    // per-component arithmetic three times over. For `DeviceGray` §10.4.2.2's conversion out
    // — a grey level "equivalent to an RGB value with all three components the same" — is
    // already in place; for the other two the number is the space's own component, and the
    // curve it leaves by rides on the display list for the backend to apply where §11.4.7
    // puts the conversion (`finished` sets it). `Compositing::Grey` and
    // `Compositing::Calibrated` say what every colour becomes on the way in. The one thing
    // that sends the page back to the device is a group inside it changing the space with
    // something compositing in it, whose `Do` would need a conversion per pixel; the device
    // run then reports it, as it always has. The seam is kept, because one run has one seam
    // and the annotations' appearance streams inherit the page's space (Table 145). ADRs
    // 0790 and 0792.
    // And §11.3.4's three-component CIE-based case takes the same branch since ADR 0797: a
    // `CalRGB` or `ICCBased` 'RGB ' page group composites the space's three components and
    // the cube they leave by rides on the display list beside the curve.
    let own_space = transparency::page_own_space(document, page, &presses);
    if let Ok(Some(own_space)) = &own_space {
        let (mut grey, drawable, checkpoint) = interpret_into(
            document,
            page,
            state,
            own_space.clone(),
            &presses,
            fonts,
            references,
            keep,
            ledger,
            crate::colour::DeviceSpots::default(),
        );
        if drawable {
            // §10.8.3's separations of a page composited in its own one or three components:
            // the process separation in that space, and the spot planes beside it (ADR 1329).
            if state.separation_simulation() {
                let separated = separate_drawn(
                    document, page, state, own_space, &presses, fonts, references, ledger,
                );
                draw_separated(&mut grey, separated);
            }
            let replacement = checkpoint
                .filter(|_| keep.is_worth_it(&grey))
                .map(|checkpoint| Replacement {
                    checkpoint,
                    presses,
                    functions: crate::function::Watched::default(),
                });
            return (grey, replacement);
        }
    }
    let (mut interpretation, _, checkpoint) = interpret_into(
        document,
        page,
        state,
        Compositing::Device,
        &presses,
        fonts,
        references,
        keep,
        ledger,
        crate::colour::DeviceSpots::default(),
    );
    if let Err(error) = own_space {
        interpretation
            .unsupported
            .push(Unsupported::TransparencyGroup {
                detail: format!(
                    "{}; the page uses the device's compositing route",
                    error.why()
                ),
            });
    }
    // §10.8.3's separations of a page drawn on the device's components: on the simulated
    // device's own press where the page states no space of its own, and beside the device's
    // three components where it states one; asked only where a reader asked for the simulation
    // (ADRs 1311, 1329).
    if state.separation_simulation() {
        let separated = separate_drawn(
            document,
            page,
            state,
            &Compositing::Device,
            &presses,
            fonts,
            references,
            ledger,
        );
        draw_separated(&mut interpretation, separated);
    }
    // A checkpoint kept for the magnification alone, which the pass then found nothing to use, is
    // dropped rather than kept: the seam's condition is Table 167's bit read off the file, and
    // `draw_annotations` may decline to draw the annotation that set it (§12.5.3's Hidden,
    // §8.11.3.3's `/OC`, §12.6.4.11's action, §6.3.2.2's delegation), in which case the page is not
    // view-dependent after all and a replacement of it would be a second copy of a list nothing
    // will ask for.
    let replacement = checkpoint
        .filter(|_| keep.is_worth_it(&interpretation))
        .map(|checkpoint| Replacement {
            checkpoint,
            presses,
            functions: crate::function::Watched::default(),
        });
    (interpretation, replacement)
}

/// §11.4.7's page interpreted once per plane of its separations and the runs put together, or
/// `None` where the page cannot be drawn in them.
///
/// The planes are [`crate::colour::Plane::PROCESS`], interpreted in that order. They differ only
/// in what a colour resolves to, so the first run's answer to whether the page can be drawn in the
/// blending space is every run's, and the page stops there rather than interpreting the rest. And
/// their geometry is identical by construction — which is what this checks, because the planes
/// are put together per pixel and a command in one and not another would be composited against a
/// shape that never drew it. A mismatch falls through to the device's components and the report,
/// which is the answer a page with no press is given. ADRs 0262, 1281.
#[expect(
    clippy::too_many_arguments,
    reason = "the inputs `interpret_into` threads, one parameter each, as `Interpreter::for_page` \
              takes them"
)]
fn in_planes(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    press: &Arc<crate::colour::Press>,
    presses: &crate::colour::Presses,
    fonts: &FontCache,
    references: &Supply,
    ledger: Option<&std::cell::RefCell<Ledger>>,
) -> Option<Interpretation> {
    let [first, rest @ ..] = crate::colour::Plane::PROCESS;
    let (mut separated, drawable, _) = interpret_into(
        document,
        page,
        state,
        Compositing::Subtractive(
            first,
            Arc::clone(press),
            crate::colour::DeviceSpots::default(),
        ),
        presses,
        fonts,
        references,
        Keep::Nothing,
        ledger,
        crate::colour::DeviceSpots::default(),
    );
    if !drawable {
        return None;
    }
    let digest = separated.display_list.geometry_digest();
    let mut companions = Vec::with_capacity(rest.len());
    for plane in rest {
        let (run, _, _) = interpret_into(
            document,
            page,
            state,
            Compositing::Subtractive(
                plane,
                Arc::clone(press),
                crate::colour::DeviceSpots::default(),
            ),
            presses,
            fonts,
            references,
            Keep::Nothing,
            ledger,
            crate::colour::DeviceSpots::default(),
        );
        if run.display_list.geometry_digest() != digest {
            return None;
        }
        companions.push(run.display_list);
    }
    // `pdf_render` holds a page's planes as the list itself and one companion, which is the
    // shape `Plane::PROCESS` has; a plane it has no place for is ADR 1281's next stage.
    // not a repair: a count of this reader's own planes, not a value the file states; a page
    //   needing another declines the separated drawing (None).
    let [black] = <[DisplayList; 1]>::try_from(companions).ok()?;
    separated
        .display_list
        .set_blending(press.blending_space(), black);
    if state.separation_simulation() {
        let planes = separate(
            document,
            page,
            state,
            &ProcessPlanes::Press(Arc::clone(press)),
            presses,
            fonts,
            references,
            ledger,
        );
        draw_separated(&mut separated, planes);
    }
    Some(separated)
}

/// Makes a page's §10.8.3 separation the page that is drawn, where one was made, and says so where
/// one was given up.
///
/// The separated list replaces the one the interpretation drew, because under the reader's
/// simulation the separation *is* the page: step d) of the clause's steps is "Convert the result
/// to the actual device colour space and output it". Everything else the interpretation holds —
/// its text, its links, its reports — is the drawn run's and stays, because every plane is one
/// interpretation of the same content stream and they differ in what a colour resolved to alone.
/// A mark in a colourant past the simulated device's planes is reported here, where the page it
/// reverted on is the page a person sees (ADR 1317). A separation given up is reported here too:
/// the page then takes the four steps per painting operation (ADR 1229), which is a different
/// press from the one the reader asked for, and a fallback nobody hears about is trap 5 (ADR
/// 1329).
fn draw_separated(
    interpretation: &mut Interpretation,
    separated: Result<(crate::colourants::Separation, DisplayList), NotSeparated>,
) {
    let (record, list) = match separated {
        Ok(separated) => separated,
        Err(NotSeparated::Nothing) => return,
        Err(NotSeparated::GivenUp(reason) | NotSeparated::Undrawable(reason)) => {
            interpretation
                .unsupported
                .push(Unsupported::SeparationGivenUp { reason });
            interpretation.unsupported.sort_unstable();
            return;
        }
    };
    if !record.without_a_plane().is_empty() {
        let colourants: Vec<String> = record
            .without_a_plane()
            .iter()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            .collect();
        interpretation
            .unsupported
            .push(Unsupported::SpotColourantsWithoutAPlane {
                colourants: colourants.join(", "),
            });
    }
    let mut list = list;
    // §10.5 on the simulated device: "Transfer functions shall always operate in the native
    // colour space of the output device", and a press's is its process and spot colourants, so a
    // backend applies the functions to the planes before steps b) to d) compose them rather than
    // to the composed colour (ADR 3769) — on a page whose group composites in one or three
    // components, after its result is converted onto the press (ADR 3857).
    if list.blending().is_some() || list.press_conversion().is_some() {
        list.set_transfer_device(pdf_render::TransferDevice::SimulatedPress);
    }
    interpretation.display_list = list;
    interpretation.separation = Some(record);
}

/// The process separation §10.8.3's simulated device is given for one page.
///
/// Step a) processes the page "as if separations were to be created for a simulated device that
/// supports subtractive process colourants and possibly spot colours", and §11.7.3 says what a
/// group's own colour space does to the two kinds: a spot colour "shall not be subject to
/// conversion to or from the colour space of the enclosing transparency group or page", while
/// "process colours may be subject to conversion to and from the group's colour space". So the
/// spot planes are the same on every page and the process separation is whatever the page group
/// composites its process colours in (ADR 1329).
enum ProcessPlanes {
    /// A page compositing in a press — its own four-component group, or the simulated device's
    /// where it states none: the process colourants on [`crate::colour::Plane::PROCESS`]'s two
    /// planes, in the device's native colour space.
    Press(Arc<crate::colour::Press>),
    #[expect(
        clippy::doc_markdown,
        reason = "the paragraph quotes §11.7.3 verbatim, and a quotation may not gain backticks"
    )]
    /// A page whose group composites in one or three components: the process separation is one
    /// run in that `compositing`, whose result is converted onto `spot_press`, the simulated
    /// device's ([`own_onto_press`]), and the spot planes are drawn on that press, whose process
    /// colourants no mark on this page may name — "\[i]f any other colour
    /// space has been specified for the group, the Separation or DeviceN colour space shall be
    /// converted to its alternate colour space".
    Own {
        /// What the page composites in, as the page that is drawn composited in it.
        compositing: Compositing,
        /// Step a)'s press: the spot planes' runs are drawn on it, and the process run's result is
        /// converted onto it.
        spot_press: Arc<crate::colour::Press>,
    },
}

impl ProcessPlanes {
    /// One compositing per plane of the simulated device carrying `spots`: the process planes
    /// first, and how many of them there are.
    fn runs(&self, spots: &crate::colour::DeviceSpots) -> (Vec<Compositing>, usize) {
        let (mut runs, spot_press) = match self {
            Self::Press(press) => (
                crate::colour::Plane::PROCESS
                    .into_iter()
                    .map(|plane| Compositing::Subtractive(plane, Arc::clone(press), spots.clone()))
                    .collect::<Vec<_>>(),
                press,
            ),
            Self::Own {
                compositing,
                spot_press,
            } => (vec![compositing.clone()], spot_press),
        };
        let process_count = runs.len();
        runs.extend((0..spots.planes()).map(|index| {
            Compositing::Subtractive(
                crate::colour::Plane::Spot(index),
                Arc::clone(spot_press),
                spots.clone(),
            )
        }));
        (runs, process_count)
    }

    /// Plane `index` of [`ProcessPlanes::runs`], by name, for the sentence that gives it up.
    fn plane_name(&self, index: usize, process_count: usize) -> String {
        match (self, index) {
            (Self::Press(_), 0) => "chromatic process plane".to_owned(),
            (Self::Press(_), 1) => "black process plane".to_owned(),
            (Self::Own { .. }, 0) => "process plane".to_owned(),
            _ => format!("spot plane {}", index.saturating_sub(process_count)),
        }
    }
}

/// Why a page's §10.8.3 separation was not made.
enum NotSeparated {
    /// There is nothing to make: the reader did not ask for the simulation, or the page is drawn
    /// in a compositing that is no page's (a mask's).
    Nothing,
    /// The planes could not be made, with the sentence the page's report carries.
    GivenUp(String),
    /// A plane could not be drawn in the space it composites in, with the same sentence: the
    /// one reason [`separate_drawn`] answers with another process separation.
    Undrawable(String),
}

/// The process separation for a page drawn in `drawn` — which [`interpreted`] chose, or which a
/// [`Replacement`] kept (ADR 1329).
fn process_planes(
    document: &Document,
    page: &Page,
    drawn: &Compositing,
    presses: &crate::colour::Presses,
) -> Result<ProcessPlanes, NotSeparated> {
    let no_press = |refused: crate::colour::NoPress| {
        NotSeparated::GivenUp(match refused {
            crate::colour::NoPress::Poisoned | crate::colour::NoPress::Spent => format!(
                "the page's output intent names a press and {}, so step a)'s simulated device has \
                 no process colourants",
                refused.why()
            ),
            crate::colour::NoPress::Unsampled => {
                "the page's output intent is a four-component profile this reader cannot sample \
                 into a press, so step a)'s simulated device has no process colourants"
                    .to_owned()
            }
        })
    };
    match drawn {
        Compositing::Subtractive(_, press, _) => Ok(ProcessPlanes::Press(Arc::clone(press))),
        Compositing::Device if !page_states_a_space(document, page) => {
            simulated_press(document, page, presses)
                .map(ProcessPlanes::Press)
                .map_err(no_press)
        }
        Compositing::Device
        | Compositing::Grey
        | Compositing::Calibrated(_)
        | Compositing::Additive(_) => simulated_press(document, page, presses)
            .map(|spot_press| ProcessPlanes::Own {
                compositing: drawn.clone(),
                spot_press,
            })
            .map_err(no_press),
        // A mask's channel is never a page's.
        Compositing::Luminosity(_) => Err(NotSeparated::Nothing),
    }
}

/// [`separate`] for a page drawn in `drawn`, with the process separation [`process_planes`] names
/// for it — and, where that is the simulated device's press on a page drawn on the device's
/// components and a plane cannot be drawn in it, the device's components themselves.
///
/// Step a) leaves the device's process colourants to the processor — "\[t]he PDF processor
/// determines what process colours and possible spot colours the simulated device is to have" —
/// and a press whose pair cannot hold a group inside the page (§11.6.6's conversion at a `Do`
/// that the pair does not carry) is a press this page cannot be printed on. The page is drawn on
/// the device's three components whether or not anybody asked for the simulation, so those are
/// its process separation then, as they are for a page whose group states `/DeviceRGB`, and its
/// spot colourants still combine on their planes (ADR 1329).
#[expect(
    clippy::too_many_arguments,
    reason = "the inputs `separate` takes, and what the page was drawn in"
)]
fn separate_drawn(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    drawn: &Compositing,
    presses: &crate::colour::Presses,
    fonts: &FontCache,
    references: &Supply,
    ledger: Option<&std::cell::RefCell<Ledger>>,
) -> Result<(crate::colourants::Separation, DisplayList), NotSeparated> {
    if !state.separation_simulation() {
        return Err(NotSeparated::Nothing);
    }
    let process = process_planes(document, page, drawn, presses)?;
    let separated = separate(
        document, page, state, &process, presses, fonts, references, ledger,
    );
    match (separated, &process) {
        (Err(NotSeparated::Undrawable(_)), ProcessPlanes::Press(press))
            if *drawn == Compositing::Device =>
        {
            let own = ProcessPlanes::Own {
                compositing: Compositing::Device,
                spot_press: Arc::clone(press),
            };
            separate(
                document, page, state, &own, presses, fonts, references, ledger,
            )
        }
        (separated, _) => separated,
    }
}

/// ISO 32000-2 §10.8.3 step a)'s separations of `page`, where the reader asked for the simulation:
/// one interpretation per plane of the simulated device, whose process plates are there whether
/// or not the page names a spot colourant (ADR 2736).
///
/// > Process the PDF as if separations were to be created for a simulated device that supports
/// > subtractive process colourants and possibly spot colours. The PDF processor determines what
/// > process colours and possible spot colours the simulated device is to have.
///
/// The process colourants are `process`'s ([`ProcessPlanes`]) and the spot colourants are
/// [`crate::colourants::spot_colourants`]'s, [`crate::colourants::MAX_SPOT_PLANES`] of them at
/// most. Every spot plane is the whole page run once under [`Compositing::Subtractive`] carrying
/// those spot colourants, so each colour is resolved to that plane's colourants by §11.7.3's paint
/// (`pdf_colour::colour::DeviceSpots`); the process runs carry them too, as their press does or
/// beside a space of one or three components (`Compositing::paint_beside`). **§11.7.3's single
/// shape and opacity** — "Only a single shape value and opacity value shall be maintained at each
/// point in the computed group results; they shall apply to both process and spot colour
/// components" — is what the digests check: every process plane must have drawn the first's
/// geometry, and every spot plane its shape (`DisplayList::shape_digest`, which leaves out the
/// conversions a group applies to its process colours and not to its spot ones), or the
/// separation is given up with the plane named.
///
/// Given up too where a run cannot be drawn in its space and where a spot colourant's own space
/// does not parse, so that step b) has no separation to convert. ADRs 1311, 1329.
///
/// What is returned is the model's record of the separation and the page's display list drawn in
/// it — the chromatic plane carrying the black plane and the spot planes
/// (`pdf_render::DisplayList::set_separated`), or the one process plane carrying the spot planes
/// beside its conversion onto the press (`pdf_render::DisplayList::set_spot_planes`) — with each colourant's step b) sampled
/// ([`crate::colourants::SpotColourants::flat_curves`]) and §11.7.4.2's rule applied to every spot
/// plane — "If the specified blend mode is not separable or not white-preserving, it shall apply
/// only to process colour components, and the Normal blend mode shall be substituted for spot
/// colours" — after the planes were checked against one another, because the rule changes a spot
/// plane's modes and not its structure. ADR 1317.
#[expect(
    clippy::too_many_arguments,
    reason = "the inputs `interpret_into` threads, one parameter each, as `in_planes` takes them"
)]
fn separate(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    process: &ProcessPlanes,
    presses: &crate::colour::Presses,
    fonts: &FontCache,
    references: &Supply,
    ledger: Option<&std::cell::RefCell<Ledger>>,
) -> Result<(crate::colourants::Separation, DisplayList), NotSeparated> {
    if !state.separation_simulation() {
        return Err(NotSeparated::Nothing);
    }
    let named = crate::colourants::spot_colourants(document, page);
    // Asked only where the simulation is, above. What there is to say of the intent, the page's own
    // interpretation says.
    let unheard = &mut Vec::new();
    let (intent, grey) =
        colour::output_intent_reading(document, Some(&page.dict), true, None, unheard);
    let named = named.readable(
        document,
        &page.resources,
        crate::colour::Reading::new(intent.as_ref()).under_grey(grey),
    );
    // Step a)'s device "supports subtractive process colourants and possibly spot colours": a
    // page naming no spot colourant is still separated on a press, into its process plates alone,
    // because those plates are where §8.6.7's overprint and a press's own conversion happen
    // (ADR 2736). A page compositing in one or three components is separated too, spot planes or
    // none, because its result reaches those plates through §11.7.4.2's conversion "to the device
    // colour space" (`own_onto_press`, ADR 3857).
    let spots = match process {
        ProcessPlanes::Press(press) => named.device(Some(press)),
        ProcessPlanes::Own { .. } => named.device(None),
    };
    let (runs, process_count) = process.runs(&spots);
    let plane_name = |index: usize| process.plane_name(index, process_count);
    let (mut lists, without_a_plane) = planes_of(runs, process_count, plane_name, |compositing| {
        let (run, drawable, _) = interpret_into(
            document,
            page,
            state,
            compositing,
            presses,
            fonts,
            references,
            Keep::Nothing,
            ledger,
            spots.clone(),
        );
        (run, drawable)
    })?;
    let plane_count = lists.len();
    let mut spot_planes = lists.split_off(process_count.min(lists.len()));
    let record = |spots: &crate::colour::DeviceSpots| {
        crate::colourants::Separation::new(
            spots.names().to_vec(),
            plane_count,
            without_a_plane.iter().cloned().collect(),
        )
    };
    if spot_planes.is_empty() {
        return process_alone(document, page, process, lists).map(|list| (record(&spots), list));
    }
    for plane in &mut spot_planes {
        plane.substitute_blend_modes(BlendMode::on_spot_colourants);
    }
    let curves = named
        .flat_curves(
            document,
            &page.resources,
            crate::colour::Reading::new(intent.as_ref()).under_grey(grey),
            spots.names().len(),
        )
        .ok_or_else(|| {
            NotSeparated::GivenUp(
                "a spot colourant's own colour space does not parse, so step b) has no curve to \
                 convert its separation through"
                    .to_owned(),
            )
        })?;
    let (process_to_flat, flat_to_device) = crate::colour::separation_conversions();
    let spot = pdf_render::SpotSeparation::new(
        curves,
        spot_planes,
        process_to_flat.clone(),
        flat_to_device.clone(),
    )
    .ok_or_else(|| {
        NotSeparated::GivenUp(
            "every spot colourant the page names is past the plane bound, so the simulated device \
             has no spot plane"
                .to_owned(),
        )
    })?;
    let mut lists = lists.into_iter();
    let separated = match process {
        ProcessPlanes::Press(press) => {
            let (Some(mut chromatic), Some(black)) = (lists.next(), lists.next()) else {
                return Err(NotSeparated::Nothing);
            };
            chromatic.set_separated(press.blending_space(), black, spot);
            chromatic
        }
        ProcessPlanes::Own {
            compositing,
            spot_press,
        } => {
            let Some(mut own) = lists.next() else {
                return Err(NotSeparated::Nothing);
            };
            own.set_spot_planes(
                own_onto_press(document, page, compositing, spot_press)?,
                spot,
            );
            own
        }
    };
    Ok((record(&spots), separated))
}

/// [`separate`]'s answer for a page naming no spot colourant: its process `lists` alone.
///
/// A press with no spot plane is §11.4.7's pair and nothing beside it: steps b) and c) have one
/// separation to multiply, which is the pair converted out of the press. A page compositing in one
/// or three components with none is its list carried onto the press ([`own_onto_press`]).
fn process_alone(
    document: &Document,
    page: &Page,
    process: &ProcessPlanes,
    lists: Vec<DisplayList>,
) -> Result<DisplayList, NotSeparated> {
    let mut lists = lists.into_iter();
    match (process, lists.next(), lists.next()) {
        (ProcessPlanes::Press(press), Some(mut chromatic), Some(black)) => {
            chromatic.set_blending(press.blending_space(), black);
            Ok(chromatic)
        }
        (
            ProcessPlanes::Own {
                compositing,
                spot_press,
            },
            Some(mut own),
            None,
        ) => {
            own.set_press_conversion(own_onto_press(document, page, compositing, spot_press)?);
            Ok(own)
        }
        _ => Err(NotSeparated::Nothing),
    }
}

/// The conversion that carries a page compositing in one or three components onto §10.8.3's
/// simulated press, `press`: a cube from the page group's components to the press's four inks,
/// and the press's own conversion out of them.
///
/// Step a)'s device is the press, and §10.5 puts its functions "in the native colour space of the
/// output device", which §11.7.4.2 reaches from a group of another space only "after the group's
/// results have been converted to the device colour space". So the page's composited result is
/// converted as a colour in its group's space is converted onto that press
/// (`crate::colour::Press::ink_cube`) — `DeviceRGB`'s components for a page compositing on the
/// device's own three, `DeviceGray`'s for one compositing in it, and the space the page group
/// states, parsed as the compositing parsed it, for the CIE-based ones — under the initial
/// graphics state's rendering, the page group's (§11.7.5.3). Given up by name where the space no
/// longer parses or is not of one or three components, which the compositing chosen from it makes
/// unreachable. ADR 3857, which closes ADR 3805's departure.
fn own_onto_press(
    document: &Document,
    page: &Page,
    compositing: &Compositing,
    press: &crate::colour::Press,
) -> Result<pdf_render::PressConversion, NotSeparated> {
    let space = match compositing {
        Compositing::Device => Some(ColourSpace::Rgb),
        Compositing::Grey => Some(ColourSpace::Gray),
        Compositing::Calibrated(_) | Compositing::Additive(_) => {
            transparency::page_own_colour_space(document, page)
        }
        Compositing::Luminosity(_) | Compositing::Subtractive(..) => None,
    };
    let rendering = GraphicsState::initial(Transform::IDENTITY).rendering();
    space
        .and_then(|space| press.ink_cube(&space, rendering))
        .map(|inks| pdf_render::PressConversion::new(inks, press.blending_space()))
        .ok_or_else(|| {
            NotSeparated::GivenUp(
                "the page group's colour space has no conversion onto the simulated device's \
                 process colourants"
                    .to_owned(),
            )
        })
}

/// [`separate`]'s runs, one per plane, each `interpret`ed and checked against the first: the
/// process planes by their whole geometry, and the spot planes by the shape
/// (`DisplayList::shape_digest`) §11.7.3 keeps single for every colour component. A plane that
/// cannot be drawn or drew another structure gives the separation up, named by `plane_name`.
fn planes_of(
    runs: Vec<Compositing>,
    process_count: usize,
    plane_name: impl Fn(usize) -> String,
    mut interpret: impl FnMut(Compositing) -> (Interpretation, bool),
) -> Result<(Vec<DisplayList>, BTreeSet<pdf_syntax::Name>), NotSeparated> {
    let mut lists = Vec::with_capacity(runs.len());
    let mut without_a_plane = BTreeSet::new();
    let mut first = None;
    for (index, compositing) in runs.into_iter().enumerate() {
        // The device's own components answer to no drawability question: a page drawn on them is
        // drawn whatever it states, and its departures are the drawn run's reports.
        let answers = compositing != Compositing::Device;
        let (run, drawable) = interpret(compositing);
        if answers && !drawable {
            return Err(NotSeparated::Undrawable(format!(
                "its {} cannot be drawn in the space it composites in (§11.6.6)",
                plane_name(index)
            )));
        }
        let drawn = (
            run.display_list.geometry_digest(),
            run.display_list.shape_digest(),
        );
        let (geometry, shape) = *first.get_or_insert(drawn);
        let same = if index < process_count {
            drawn.0 == geometry
        } else {
            drawn.1 == shape
        };
        if !same {
            return Err(NotSeparated::GivenUp(format!(
                "its {} drew a different structure from its first, and §11.7.3 keeps a single \
                 shape and opacity for every colour component",
                plane_name(index)
            )));
        }
        if let Some(record) = &run.separation {
            without_a_plane.extend(record.without_a_plane().iter().cloned());
        }
        lists.push(run.display_list);
    }
    Ok((lists, without_a_plane))
}

/// Whether `page`'s group states a blending colour space of its own (§11.4.7).
fn page_states_a_space(document: &Document, page: &Page) -> bool {
    document
        .get_key(&page.dict, "Group")
        .as_dict()
        .is_some_and(|group| !document.get_key(group, "CS").is_null())
}

/// The process colourants of §10.8.3's simulated device.
///
/// Step a)'s device "supports subtractive process colourants", and the clause says where they
/// come from: "A default DestOutputProfile , if available for a subtractive device, or
/// ColorantTable values, if available for a subtractive device, should be consulted to determine
/// the process colours to use". So the press is §14.11.5's four-component intent where the
/// document states one, and the assumed inks of ADR 0263 where it does not. It is the press a
/// page stating no blending space of its own is separated in, and the press a page stating one
/// of one or three components has its spot planes drawn on (ADRs 1311, 1329). An error where the
/// intent is a four-component profile no press can be sampled from, or the table of presses was
/// poisoned (ADR 2170).
#[expect(
    clippy::doc_markdown,
    reason = "the paragraph quotes §10.8.3 verbatim, and a quotation may not gain backticks"
)]
fn simulated_press(
    document: &Document,
    page: &Page,
    presses: &crate::colour::Presses,
) -> Result<Arc<crate::colour::Press>, crate::colour::NoPress> {
    match output_intent_space(document, Some(&page.dict)) {
        Some(ColourSpace::Icc { profile }) if profile.channels() == 4 => {
            presses.press_for_profile(&profile, Rendering::compensating())
        }
        _ => Ok(crate::colour::assumed_press()),
    }
}

impl Interpreter<'_> {
    /// What §10.8.3's simulated device changes about a run [`Interpreter::for_page`] has built.
    ///
    /// Its spot colourants, on a run that composites in something other than a press and so cannot
    /// read them off its compositing; and, on a run in a press over a page that states no blending
    /// space, the space in force, which is that device's four components — so a group inside
    /// stating them inherits "the native colour space of the output device" (§11.7.3) rather than
    /// changing the space. Nothing on a run no reader asked the simulation of (ADR 1329).
    fn on_the_simulated_device(&mut self, spots: crate::colour::DeviceSpots) {
        if !spots.is_empty() {
            self.spots_beside = spots;
        }
        if !self.spots_beside.is_empty()
            && matches!(self.compositing, Compositing::Subtractive(..))
            && self.blending.is_none()
        {
            self.blending = Some(transparency::Departure::simulated_press());
        }
    }
}

impl<'a> Interpreter<'a> {
    /// The interpreter one page starts with, before a byte of its content stream is read.
    ///
    /// Separate from [`interpret_into`] so that the page's own preparation — what a host has
    /// instructed about §12.7's widgets, what §11.4.7 gives the page to composite in — reads
    /// as the one list of answers it is, rather than as the opening third of the function
    /// that then runs the page.
    #[expect(
        clippy::too_many_arguments,
        reason = "the inputs `interpret_into` threads here, one parameter each; a struct for them \
                  would name the same eight things once more"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "one line per field of the interpreter, as `checkpoint` has: a field added is a \
                  line added here, and a `..` would take the starting value from no one's decision"
    )]
    fn for_page(
        document: &'a Document,
        page: &'a Page,
        state: &'a crate::view::ViewState,
        compositing: Compositing,
        presses: &'a crate::colour::Presses,
        across: &'a FontCache,
        references: &'a Supply,
        ledger: Option<&'a std::cell::RefCell<Ledger>>,
    ) -> Self {
        // Every run of the page writes the whole of its text, a page composited in a press twice,
        // so what a run before this one recorded of the text goes with that run's (ADR 10066).
        if let Some(ledger) = ledger {
            ledger.borrow_mut().begin_run();
        }
        let size = displayed_size(page);
        // A subtractive run's spot colourants are the run's too; `interpret_into` states them for
        // a run compositing in anything else (ADR 1329).
        let compositing_spots = compositing.spots().clone();
        // §6.3.2.2's "unless otherwise instructed", asked once per page and only where a host
        // has instructed: a document nobody has said this about pays one enum comparison, and
        // one that has pays a walk of §12.7.4.1's field tree — the same walk `Query::Fields`
        // already makes for the same page, which is what keeps the two sets identical rather
        // than similar.
        let beyond = match page_press(
            document,
            page,
            presses,
            state.output_device() == crate::view::OutputDevice::IntentPress,
        ) {
            PagePress::Beyond(beyond) => Some(beyond),
            PagePress::Device | PagePress::In(_) => None,
        };
        let mut of_the_intent = Vec::new();
        let (output_intent, grey) = colour::output_intent_reading(
            document,
            Some(&page.dict),
            state.separation_simulation(),
            Some(across),
            &mut of_the_intent,
        );
        // §6.3.2.2's "unless otherwise instructed" is a host's control standing on the screen in
        // a widget's place; a sheet of paper or an exported file holds no control, so a page made
        // for either draws every widget's appearance whoever draws it on the screen, and a filled
        // form never prints blank from a window that delegates its fields (ADR 4790).
        let delegated = match (state.purpose(), state.widget_appearances()) {
            (crate::optional_content::Purpose::View, crate::view::WidgetAppearances::Delegated) => {
                crate::form::delegated_widgets(document, page, state)
            }
            (
                crate::optional_content::Purpose::Print | crate::optional_content::Purpose::Export,
                _,
            )
            | (
                _,
                crate::view::WidgetAppearances::Drawn | crate::view::WidgetAppearances::Operated,
            ) => BTreeSet::new(),
        };
        Self {
            document,
            page_id: page.id,
            list: DisplayList::new(size),
            unsupported: report::Notes::default(),
            notes_raised: 0,
            text_operations: 0,
            segments_without_a_current_point: 0,
            glyph_coverage: FontAccounts::default(),
            glyphs: 0,
            codes_without_a_glyph: 0,
            codes_reaching_a_blank_glyph: 0,
            codes_without_a_vertical_form: 0,
            codes_without_a_character: UnnamedCodes::default(),
            operations: 0,
            form_entries: 0,
            rounds: closed_chain::Rounds::default(),
            reach_scanned: 0,
            list_budget: list_budget::ListBudget::default(),
            resident: resident::Resident::default(),
            forms: markless::FormVerdicts::default(),
            imported_pages: std::collections::HashMap::new(),
            fonts: BTreeMap::new(),
            stated_fonts: BTreeMap::new(),
            layout_fonts: crate::variable_text::LayoutFonts::sharing(document, across),
            across: Some(across),
            references,
            text: String::new(),
            described: Vec::new(),
            replaced_elements: ElementsMet::default(),
            described_elements: ElementsMet::default(),
            structure_deferred: std::cell::Cell::new(false),
            artifacts: Vec::new(),
            marked: Vec::new(),
            stream: ContentStream::Page,
            marking: Vec::new(),
            clip_extents: Vec::new(),
            inferred_separators: 0,
            word_gaps: text::WordGaps::default(),
            text_layer: Vec::new(),
            glyph_marks: Vec::new(),
            tiling_to_record: false,
            recorded_tiling: None,
            recorded_shape: None,
            tiling_cells_running: 0,
            cell_region: None,
            cell_begins: None,
            cell_box: None,
            image_marks: Vec::new(),
            tiled_fills: Vec::new(),
            unmarked_glyphs: pdf_render::UnmarkedGlyphs::default(),
            colour_marks: Vec::new(),
            colours_in_srgb: pdf_render::ColoursInSrgb::default(),
            annotation_marks: Vec::new(),
            annotation_drawing: None,
            recording_marks: false,
            associated: Vec::new(),
            measured_xobjects: Vec::new(),
            reversed_chars: 0,
            view_dependent: false,
            magnified_tiling: false,
            hand_over: None,
            text_cursor: None,
            base: base_transform(page),
            // §11.6.7's companion to `base`, and initialised from the same place: nothing has run
            // before a page's content stream, so the parameters it begins with are §8.4.1
            // Table 51's and Table 52's initial values.
            pattern_initial: PatternInitial::of(&GraphicsState::initial(base_transform(page))),
            page: size,
            page_resources: Arc::clone(&page.resources),
            shadings: crate::shading::Cache::default(),
            resource_tables: std::cell::RefCell::default(),
            icc_spaces: icc_spaces::IccSpaces::default(),
            named_spaces: named_spaces::NamedSpaces::default(),
            image_masks: crate::image::MaskCache::default(),
            image_rasters: crate::image::RasterCache::default(),
            solid_colours: colour::SolidColours::default(),
            structure: Arc::new(crate::structure::ParentTree::for_page(document, &page.dict)),
            enclosing: std::cell::RefCell::default(),
            // §14.8.1's claim first, because it is one dictionary lookup and it is false for all
            // but a sixth of the corpus; the tree only for a document that made it.
            tagged: crate::structure::MarkInfo::read(document)
                .marked
                .then(|| crate::structure::Tree::of(document))
                .flatten(),
            object_items: Vec::new(),
            met_objects: skipped::MetObjects::default(),
            stream_structures: BTreeMap::new(),
            output_intent,
            of_the_intent,
            grey,
            cmyk_group: page_cmyk_group(document, page),
            optional_content: state.optional_content().cloned(),
            view: Cow::Borrowed(state),
            delegated,
            annotations_clipped_to: None,
            hidden: 0,
            glyph_depth: 0,
            soft_mask_depth: 0,
            nesting: 0,
            chain: Vec::new(),
            descriptions_running: Vec::new(),
            glyph_readings: run::GlyphReadings::default(),
            uncoloured: false,
            shape_only_glyph: false,
            enclosing_knockout: None,
            // §8.4.1 Table 51 gives the alpha source parameter an initial value of `false`,
            // so a page that never states `gs` paints entirely under §11.6.4.3's opacity
            // reading.
            readings: Readings::open(false, 0),
            compositing,
            blending: page_blending_space(document, page),
            blending_changed: false,
            // Nothing encloses the page's own content stream, so §11.7.5.2's fifth and sixth
            // conditions hold vacuously until a `Do` or a pattern fill narrows them.
            opaque_ancestry: true,
            transfers: pdf_render::TransferBuilder::default(),
            transfer_maps: Vec::new(),
            overprint_opaque_for: [None, None],
            tiling_cell: false,
            tiling_cell_opaque: true,
            nested_space_departed: false,
            without_a_plane: BTreeSet::new(),
            spots_beside: compositing_spots,
            into_parent: BTreeMap::new(),
            one_colour: transparency::OneColour::default(),
            presses,
            blending_beyond: beyond,
            ledger,
        }
    }

    /// Everything this interpretation has accumulated, so that a later run can carry on from here.
    ///
    /// **The destructure below is exhaustive on purpose and `..` may not be added to it.** A field
    /// added to [`Interpreter`] stops this function compiling until somebody has decided which of
    /// the three kinds it is — accumulated, memoised or derived from the page — and a `..` would
    /// make that decision silently. `doc/todo/46` states the cost of getting it wrong: a field
    /// forgotten is a report lost, on a page that still looks right.
    #[expect(
        clippy::too_many_lines,
        reason = "one line per field of the interpreter, twice over, so a field added is a line \
                  added here. The length is the guard rather than an accident: shortening it \
                  means a `..`, which is the one thing this function may not have"
    )]
    fn checkpoint(&self) -> Checkpoint {
        let Self {
            // Borrowed, or derived from the page and the view state, so [`Interpreter::for_page`]
            // produces them again from the same inputs.
            document: _,
            page_id: _,
            across: _,
            references: _,
            annotations_clipped_to: _,
            view: _,
            // False wherever a checkpoint is taken at all: `interpret_into` withholds the
            // checkpoint from a page whose content the magnification placed, because §12.5.3's
            // pass cannot re-place §8.7.3.1's lattice (ADR 1080).
            magnified_tiling: _,
            // A hand-over belongs to the run that claimed it: a checkpoint's later run re-places
            // annotations on the toolkit's thread, where nobody is drawing the page as it is read.
            hand_over: _,
            presses: _,
            base: _,
            pattern_initial: _,
            page: _,
            page_resources: _,
            structure: _,
            enclosing: _,
            tagged: _,
            output_intent: _,
            of_the_intent: _,
            grey: _,
            cmyk_group: _,
            optional_content: _,
            delegated: _,
            blending: _,
            blending_beyond: _,
            ledger: _,
            // Memos of pure functions. A resumed run starts with empty ones and computes the same
            // answers — the cost is that an annotation's appearance loads its own fonts, shadings
            // and images again, which `Self::across` already answers for the fonts. Carrying them
            // would be carrying a decoded image per notch to save a decode the annotation half
            // rarely makes.
            fonts: _,
            stated_fonts: _,
            layout_fonts: _,
            shadings: _,
            resource_tables: _,
            icc_spaces: _,
            named_spaces: _,
            image_masks: _,
            image_rasters: _,
            solid_colours: _,
            stream_structures: _,
            clip_extents: _,
            // A cache of answers that depend on the document alone (ADR 4075).
            forms: _,
            imported_pages: _,
            // The annotation pass's own, and empty where a checkpoint is taken: the checkpoint is
            // the page before that pass, which `replace` runs again from nothing (ADR 4341).
            annotation_marks: _,
            annotation_drawing: _,
            recording_marks: _,
            into_parent: _,
            // Refused only inside a pair's second attempt, which no seam falls in; the count is
            // compared only within one group's runs.
            one_colour: _,
            // Empty at every seam a checkpoint is taken at, because nothing nested is running.
            chain: _,
            // One fill's, set before it tiles and taken by its mark, so no seam falls inside it.
            tiling_to_record: _,
            recorded_tiling: _,
            recorded_shape: _,
            tiling_cells_running: _,
            cell_region: _,
            cell_begins: _,
            cell_box: _,
            descriptions_running: _,
            glyph_readings: _,
            // Accumulated: the tail of every one of these is what the annotation pass appends.
            list,
            unsupported,
            notes_raised,
            text_operations,
            segments_without_a_current_point,
            glyph_coverage,
            glyphs,
            codes_without_a_glyph,
            codes_reaching_a_blank_glyph,
            codes_without_a_vertical_form,
            codes_without_a_character,
            operations,
            form_entries,
            rounds,
            reach_scanned,
            list_budget,
            resident,
            text,
            described,
            replaced_elements,
            described_elements,
            structure_deferred,
            artifacts,
            marked,
            object_items,
            met_objects,
            marking,
            associated,
            measured_xobjects,
            reversed_chars,
            view_dependent,
            text_cursor,
            text_layer,
            glyph_marks,
            image_marks,
            tiled_fills,
            unmarked_glyphs,
            colour_marks,
            colours_in_srgb,
            inferred_separators,
            word_gaps,
            stream,
            hidden,
            glyph_depth,
            soft_mask_depth,
            nesting,
            uncoloured,
            shape_only_glyph,
            enclosing_knockout,
            readings,
            compositing,
            blending_changed,
            opaque_ancestry,
            transfers,
            transfer_maps,
            // Read only by the mark its overprint decision was made for, which is drawn before
            // any checkpoint could be taken between the two.
            overprint_opaque_for: _,
            // Scoped by `Interpreter::tile` with `mem::replace`, so a checkpoint's rollback
            // cannot land inside a cell and nothing has to be carried across one.
            tiling_cell: _,
            tiling_cell_opaque: _,
            nested_space_departed,
            // Filled only on a run carrying spot planes, and such a run keeps no checkpoint:
            // `separate` interprets its planes with `Keep::Nothing` (ADR 1311).
            without_a_plane: _,
            // Set once for a run and never changed but around a soft mask's group, which
            // restores it; and such a run keeps no checkpoint either (ADR 1329).
            spots_beside: _,
        } = self;
        Checkpoint {
            list: list.clone(),
            unsupported: unsupported.clone(),
            notes_raised: *notes_raised,
            text_operations: *text_operations,
            segments_without_a_current_point: *segments_without_a_current_point,
            glyph_coverage: glyph_coverage.clone(),
            glyphs: *glyphs,
            codes_without_a_glyph: *codes_without_a_glyph,
            codes_reaching_a_blank_glyph: *codes_reaching_a_blank_glyph,
            codes_without_a_vertical_form: *codes_without_a_vertical_form,
            codes_without_a_character: *codes_without_a_character,
            operations: *operations,
            form_entries: *form_entries,
            rounds: *rounds,
            reach_scanned: *reach_scanned,
            list_budget: *list_budget,
            resident: resident.clone(),
            text: text.clone(),
            described: described.clone(),
            replaced_elements: replaced_elements.clone(),
            described_elements: described_elements.clone(),
            structure_deferred: structure_deferred.get(),
            artifacts: artifacts.clone(),
            marked: marked.clone(),
            object_items: object_items.clone(),
            met_objects: met_objects.clone(),
            marking: marking.clone(),
            associated: associated.clone(),
            measured_xobjects: measured_xobjects.clone(),
            reversed_chars: *reversed_chars,
            view_dependent: *view_dependent,
            text_cursor: *text_cursor,
            text_layer: text_layer.clone(),
            glyph_marks: glyph_marks.clone(),
            image_marks: image_marks.clone(),
            tiled_fills: tiled_fills.clone(),
            unmarked_glyphs: *unmarked_glyphs,
            colour_marks: colour_marks.clone(),
            colours_in_srgb: *colours_in_srgb,
            inferred_separators: *inferred_separators,
            word_gaps: word_gaps.clone(),
            stream: *stream,
            hidden: *hidden,
            glyph_depth: *glyph_depth,
            soft_mask_depth: *soft_mask_depth,
            nesting: *nesting,
            uncoloured: *uncoloured,
            shape_only_glyph: *shape_only_glyph,
            enclosing_knockout: *enclosing_knockout,
            readings: *readings,
            compositing: compositing.clone(),
            blending_changed: *blending_changed,
            opaque_ancestry: *opaque_ancestry,
            transfers: transfers.clone(),
            transfer_maps: transfer_maps.clone(),
            nested_space_departed: *nested_space_departed,
        }
    }

    /// Puts a [`Checkpoint`] back into an interpreter [`Interpreter::for_page`] has just built.
    ///
    /// The destructure is exhaustive for [`Interpreter::checkpoint`]'s reason, and every binding
    /// is used: a field this stopped installing would be a warning, and warnings are errors here.
    #[expect(
        clippy::too_many_lines,
        reason = "one line per field of the checkpoint, twice over, as in `checkpoint` itself. \
                  The length is the guard: shortening it means a `..`, which would let a field \
                  this stopped installing pass without a word"
    )]
    fn restore(&mut self, checkpoint: Checkpoint) {
        let Checkpoint {
            list,
            unsupported,
            notes_raised,
            text_operations,
            segments_without_a_current_point,
            glyph_coverage,
            glyphs,
            codes_without_a_glyph,
            codes_reaching_a_blank_glyph,
            codes_without_a_vertical_form,
            codes_without_a_character,
            operations,
            form_entries,
            rounds,
            reach_scanned,
            list_budget,
            resident,
            text,
            described,
            replaced_elements,
            described_elements,
            structure_deferred,
            artifacts,
            marked,
            object_items,
            met_objects,
            marking,
            associated,
            measured_xobjects,
            reversed_chars,
            view_dependent,
            text_cursor,
            text_layer,
            glyph_marks,
            image_marks,
            tiled_fills,
            unmarked_glyphs,
            colour_marks,
            colours_in_srgb,
            inferred_separators,
            word_gaps,
            stream,
            hidden,
            glyph_depth,
            soft_mask_depth,
            nesting,
            uncoloured,
            shape_only_glyph,
            enclosing_knockout,
            readings,
            compositing,
            blending_changed,
            opaque_ancestry,
            transfers,
            transfer_maps,
            nested_space_departed,
        } = checkpoint;
        self.list = list;
        self.unsupported = unsupported;
        self.notes_raised = notes_raised;
        self.text_operations = text_operations;
        self.segments_without_a_current_point = segments_without_a_current_point;
        self.glyph_coverage = glyph_coverage;
        self.glyphs = glyphs;
        self.codes_without_a_glyph = codes_without_a_glyph;
        self.codes_reaching_a_blank_glyph = codes_reaching_a_blank_glyph;
        self.codes_without_a_vertical_form = codes_without_a_vertical_form;
        self.codes_without_a_character = codes_without_a_character;
        self.operations = operations;
        self.form_entries = form_entries;
        self.rounds = rounds;
        self.reach_scanned = reach_scanned;
        self.list_budget = list_budget;
        self.resident = resident;
        self.text = text;
        self.described = described;
        self.replaced_elements = replaced_elements;
        self.described_elements = described_elements;
        self.structure_deferred.set(structure_deferred);
        self.artifacts = artifacts;
        self.marked = marked;
        self.object_items = object_items;
        self.met_objects = met_objects;
        self.marking = marking;
        self.associated = associated;
        self.measured_xobjects = measured_xobjects;
        self.reversed_chars = reversed_chars;
        self.view_dependent = view_dependent;
        self.text_cursor = text_cursor;
        self.text_layer = text_layer;
        self.glyph_marks = glyph_marks;
        self.image_marks = image_marks;
        self.tiled_fills = tiled_fills;
        self.unmarked_glyphs = unmarked_glyphs;
        self.colour_marks = colour_marks;
        self.colours_in_srgb = colours_in_srgb;
        self.inferred_separators = inferred_separators;
        self.word_gaps = word_gaps;
        self.stream = stream;
        self.hidden = hidden;
        self.glyph_depth = glyph_depth;
        self.soft_mask_depth = soft_mask_depth;
        self.nesting = nesting;
        self.uncoloured = uncoloured;
        self.shape_only_glyph = shape_only_glyph;
        self.enclosing_knockout = enclosing_knockout;
        self.readings = readings;
        self.compositing = compositing;
        self.blending_changed = blending_changed;
        self.opaque_ancestry = opaque_ancestry;
        self.transfers = transfers;
        self.transfer_maps = transfer_maps;
        self.nested_space_departed = nested_space_departed;
    }
}

/// What one interpretation of a page has accumulated when its content stream has finished and
/// §12.5.3's annotation pass has not started.
///
/// `draw_annotations` runs **last** in [`interpret_into`], so everything the clause's pass
/// contributes is a tail on every one of the interpreter's accumulators — and re-placing an
/// annotation at a new magnification means keeping the content half and running that tail again.
/// This is that content half, and it is what makes a wheel notch on a page carrying a `NoZoom`
/// annotation cost the annotations rather than the page (`doc/todo/46`, ADR 0777).
///
/// **Which fields it holds is decided by the compiler**, not by this comment: see
/// [`Interpreter::checkpoint`].
#[expect(
    clippy::struct_excessive_bools,
    reason = "the same independent facts about the run in progress that `Interpreter` carries \
              and for the same reason — this is those fields and not a configuration, so \
              grouping them here would put a shape in front of a mirror"
)]
#[derive(Debug, Clone)]
struct Checkpoint {
    /// The marks the content stream made.
    list: DisplayList,
    /// What it could not draw, keyed as [`Interpreter::unsupported`] keys it.
    unsupported: report::Notes,
    /// [`Interpreter::notes_raised`], which a marked-content sequence brackets against.
    notes_raised: usize,
    /// The four counters `finished` turns into reports of their own.
    text_operations: usize,
    /// See [`Interpreter::segments_without_a_current_point`].
    segments_without_a_current_point: usize,
    /// Per-font coverage, **undrained**: the "this font drew nothing" report is computed over
    /// the whole page, and a page whose content half drew a font's glyphs and whose annotation
    /// half draws none of them must not report the font as blank. That report is why this is a
    /// checkpoint of the interpreter rather than a merge of two interpretations.
    glyph_coverage: FontAccounts,
    /// See [`Interpretation::glyphs`].
    glyphs: usize,
    /// See [`Interpretation::codes_without_a_glyph`].
    codes_without_a_glyph: usize,
    /// See [`Interpretation::codes_reaching_a_blank_glyph`].
    codes_reaching_a_blank_glyph: usize,
    /// See [`Interpretation::codes_without_a_vertical_form`].
    codes_without_a_vertical_form: usize,
    /// See [`Interpretation::codes_without_a_character`].
    codes_without_a_character: UnnamedCodes,
    /// See [`Interpreter::operations`].
    operations: usize,
    /// See [`Interpreter::form_entries`].
    form_entries: u64,
    /// See [`Interpreter::rounds`].
    rounds: closed_chain::Rounds,
    /// See [`Interpreter::reach_scanned`].
    reach_scanned: usize,
    /// See [`Interpreter::list_budget`].
    list_budget: list_budget::ListBudget,
    /// See [`Interpreter::resident`].
    resident: resident::Resident,
    /// The readback so far, which every span below is an offset into.
    text: String,
    /// See [`Interpretation::described`].
    described: Vec<crate::accessibility::Described>,
    /// See [`Interpreter::replaced_elements`].
    replaced_elements: ElementsMet,
    /// See [`Interpreter::described_elements`].
    described_elements: ElementsMet,
    /// See [`Interpretation::structure_deferred`].
    structure_deferred: bool,
    /// See [`Interpretation::artifacts`].
    artifacts: Vec<ArtifactSpan>,
    /// See [`Interpretation::marked`].
    marked: Vec<MarkedSpan>,
    /// §14.7.5.3's object content items on this page: [`Interpretation::objects`].
    ///
    /// One entry per `Do` of a form or image `XObject`, and per annotation whose appearance stream
    /// read back anything, whose own `/StructParent` makes it a content item of a structure
    /// element. Neither carries an `/MCID` of its own, so this is the only route by which
    /// §14.8.2.2.2's "all page content as well as annotations" can say such an object's text *is*
    /// in the tree — and without it every widget's value on a tagged form, and every form a tree
    /// names by `OBJR`, would be classified an artifact by absence.
    object_items: Vec<ObjectSpan>,
    /// Every object a content item can name that this page met, and whether it was ever shown;
    /// [`Interpretation::hidden_objects`] is what was not.
    met_objects: skipped::MetObjects,
    /// Marked-content sequences a malformed content stream left open, which the annotation pass
    /// would otherwise close on a stack that had not been opened.
    marking: Vec<marked::OpenSequence>,
    /// See [`Interpretation::associated_files`].
    associated: Vec<(std::ops::Range<usize>, crate::attachment::Attachment)>,
    /// See [`Interpretation::measured_xobjects`].
    measured_xobjects: Vec<crate::measurement::MeasuredXObject>,
    /// See [`Interpreter::reversed_chars`].
    reversed_chars: usize,
    /// False at every seam — nothing but §12.5.3's own pass sets it — and carried rather than
    /// assumed, because assuming it is what would make this list say something the code does not.
    view_dependent: bool,
    /// See [`Interpreter::text_cursor`].
    text_cursor: Option<(f32, f32)>,
    /// See [`Interpretation::text_layer`].
    text_layer: Vec<Placed>,
    /// See [`Interpretation::glyph_marks`].
    glyph_marks: Vec<pdf_render::GlyphMark>,
    /// See [`Interpretation::image_marks`].
    image_marks: Vec<pdf_render::ImageMark>,
    /// See [`Interpretation::tiled_fills`].
    tiled_fills: Vec<pdf_render::TiledFill>,
    /// See [`Interpretation::unmarked_glyphs`].
    unmarked_glyphs: pdf_render::UnmarkedGlyphs,
    /// See [`Interpretation::colour_marks`].
    colour_marks: Vec<pdf_render::ColourMark>,
    /// See [`Interpretation::colours_in_srgb`].
    colours_in_srgb: pdf_render::ColoursInSrgb,
    /// See [`Interpreter::inferred_separators`].
    inferred_separators: usize,
    /// See [`Interpreter::word_gaps`]: the steps the content half measured, which the
    /// annotation half adds to before the page's thresholds are read.
    word_gaps: text::WordGaps,
    /// Which content stream was running, which is [`ContentStream::Page`] at every seam.
    stream: ContentStream,
    /// The graphics-state facts §11.6, §11.7 and §9.6.4 carry across a stream boundary, each of
    /// which the annotation pass reads or narrows in turn.
    hidden: usize,
    /// See [`Interpreter::glyph_depth`].
    glyph_depth: usize,
    /// See [`Interpreter::soft_mask_depth`].
    soft_mask_depth: usize,
    /// See [`Interpreter::nesting`].
    nesting: usize,
    /// See [`Interpreter::uncoloured`].
    uncoloured: bool,
    /// See [`Interpreter::shape_only_glyph`].
    shape_only_glyph: bool,
    /// See [`Interpreter::enclosing_knockout`].
    enclosing_knockout: Option<KnockoutKind>,
    /// See [`Interpreter::readings`]; its marks index [`Self::list`], which is why the two are
    /// carried together.
    readings: Readings,
    /// What the page is painting into, which decides what a colour becomes.
    compositing: Compositing,
    /// See [`Interpreter::blending_changed`].
    blending_changed: bool,
    /// See [`Interpreter::opaque_ancestry`].
    opaque_ancestry: bool,
    /// See [`Interpreter::transfers`].
    transfers: pdf_render::TransferBuilder,
    /// See [`Interpreter::transfer_maps`].
    transfer_maps: Vec<(Arc<Transfer>, Arc<pdf_render::TransferMap>)>,
    /// See [`Interpreter::nested_space_departed`].
    nested_space_departed: bool,
}

impl Interpreter<'_> {
    /// Tells the ledger, where a caller asked for one, that a nested content stream has begun.
    ///
    /// Every site that runs one of §7.8.2's nested streams brackets the run with this pair, at
    /// the site rather than in [`Interpreter::run`], because the site is what knows the route
    /// and the object; `run` sees a decoded source and nothing else.
    pub(super) fn enter_ledger_frame(&self, route: ledger::Route, stream: Option<ObjectId>) {
        if let Some(ledger) = self.ledger {
            ledger.borrow_mut().enter(route, stream);
        }
    }

    /// The companion of [`Interpreter::enter_ledger_frame`].
    pub(super) fn leave_ledger_frame(&self) {
        if let Some(ledger) = self.ledger {
            ledger.borrow_mut().leave();
        }
    }
}

/// One interpretation of a page, into the components `compositing` names.
///
/// The second half of the answer is whether the page may be drawn in the blending space it
/// states — see [`Interpreter::blending_undrawable`], which is what decides it.
#[expect(
    clippy::too_many_arguments,
    reason = "one interpretation's inputs, threaded from the four public entry points to \
              `Interpreter::for_page`; a struct for them would name the same ten things once more"
)]
fn interpret_into(
    document: &Document,
    page: &Page,
    state: &crate::view::ViewState,
    compositing: Compositing,
    presses: &crate::colour::Presses,
    fonts: &FontCache,
    references: &Supply,
    keep: Keep,
    ledger: Option<&std::cell::RefCell<Ledger>>,
    spots: crate::colour::DeviceSpots,
) -> (Interpretation, bool, Option<Checkpoint>) {
    // **The page's `/Contents` is read through a window and never assembled into one buffer**,
    // which is road D of `doc/todo/10` §5 and ADR 0365. What it buys, measured: a
    // decompression bomb costs 8.4 MB of resident memory instead of a gibibyte, and the
    // largest honest content stream this project has met — 141 MiB in one part — is
    // interpreted from 194 MB instead of 381 MB. What it costs is 5.74% of the instructions
    // to interpret an ordinary page, and one report arriving late: a part damaged half way
    // through is met half way through, so the reader is asked twice, here and after the run.
    let mut reader = reader::ContentReader::for_page(document, page);
    let mut interpreter = Interpreter::for_page(
        document,
        page,
        state,
        compositing,
        presses,
        fonts,
        references,
        ledger,
    );
    interpreter.on_the_simulated_device(spots);
    // The page's own run on the device's components is the one whose list a drawer can paint as
    // it is read: a run in a blending space of its own is drawn with a curve or a second plane the
    // parts would not carry, and may be thrown away for the device's run besides (ADR 1855).
    if matches!(interpreter.compositing, Compositing::Device) {
        interpreter.hand_over = crate::progress::claim();
    }

    for issue in reader.take_issues() {
        interpreter.note(Unsupported::Content { issue });
    }
    // §7.3.7's dictionary, where this page was assembled from the part of it the file states
    // readably. Reported before the media box because it is the reason the media box may be
    // missing: the entry could be one of the ones after the damage.
    if let Some(damage) = page.damaged_dictionary.as_ref() {
        // How the object came to be read as a page is part of the same statement about the file,
        // because the two answers are two different claims: one is Table 31's `/Type` off the
        // producer's own bytes, the other is this reader's inference from §7.7.3.2. A reader owes
        // the difference out loud rather than presenting the second as though it were the first.
        let identification = match damage.identification {
            crate::page::PageIdentification::ItsOwnDeclaration => {
                "it is a page because those entries state Table 31's /Type /Page".to_owned()
            }
            crate::page::PageIdentification::TheTreeAndAPageOnlyEntry(entry) => format!(
                "it is a page because the page tree's /Kids names it — §7.7.3.2 makes a child a \
                 page object or a page tree node — and it states /{entry}, which only a page \
                 object may carry"
            ),
        };
        interpreter.note(Unsupported::PageDictionary {
            detail: format!(
                "this page's object states {} entr(ies) and then stops being readable at byte {} \
                 ({}), so the page is drawn from those entries alone and whatever its producer \
                 wrote after them is not here; {identification}",
                damage.entries, damage.stopped_at, damage.reason
            ),
        });
    }
    // §7.7.3.3's `/MediaBox`, which §7.7.3.4 requires of the page or of an ancestor. Reported
    // before anything is drawn because it is the frame the drawing happens in rather than one of
    // its marks: the page below is the producer's, and the rectangle it is placed on is ours.
    if let Some(substitution) = page.substituted_media_box {
        let [x0, y0, x1, y1] = page.media_box;
        interpreter.note(Unsupported::MediaBox {
            detail: format!(
                "{} — the page is drawn on {} × {} at [{x0} {y0} {x1} {y1}], \
                 which is this reader's default and not the producer's",
                match substitution {
                    crate::page::MediaBoxSubstitution::Absent =>
                        "no /MediaBox anywhere in the page's ancestry (§7.7.3.4)",
                    crate::page::MediaBoxSubstitution::NotARectangle =>
                        "a /MediaBox that is not §7.9.5's four finite numbers",
                    crate::page::MediaBoxSubstitution::Empty =>
                        "a /MediaBox enclosing no area, which §7.9.5 admits as a rectangle \
                         and Table 31 does not admit as a medium",
                },
                x1 - x0,
                y1 - y0,
            ),
        });
    }
    // §8.11.4.4's automatic states, for the two categories that ask about this machine rather
    // than about the document and that no host has answered. Reported once per page rather than
    // per group, because what a reader can do about it is the same either way — and what they
    // can do is now a thing rather than nothing, which is why the sentence names it.
    let unresolved: Vec<&'static str> = interpreter
        .optional_content
        .as_ref()
        .map_or_default(crate::optional_content::OptionalContent::unresolved_usage)
        .to_vec();
    for category in unresolved {
        interpreter.note(Unsupported::OptionalContent {
            detail: format!(
                "a /AS usage application dictionary asks for the {category} category, which is \
                 a question about this reader rather than about the document and which nothing \
                 has answered"
            ),
        });
    }

    let base = base_transform(page);
    // §14.11.2.1: "[t]he crop box defines the region to which the contents of the page shall be
    // clipped (cropped) when displayed or printed", and §12.2's `/ViewClip` may name a different
    // one of §14.11.2's five boxes — "the page boundary to which the contents of a page shall be
    // clipped when viewing the document on the screen", defaulting to `CropBox`. So the boundary
    // stated here is `clip_box` rather than the crop box by name, and the two are one rectangle
    // for every document that states no preference.
    //
    // **Stated on the list rather than built as a clipping path**, and that is a measurement
    // rather than a preference: a `Clip` would cost every page a page-sized coverage mask and a
    // masked composite per command, and the population that marks outside its own boundary at
    // all is a few percent (`examples/crop_box_census`). `pdf_render::crop_to_page` is where it
    // is applied, once per target, by all three rasterisers.
    interpreter.list.set_content_clip(content_clip(page, base));
    let initial = GraphicsState::initial(base);
    interpreter.enter_ledger_frame(ledger::Route::Page, page.id);
    interpreter.open_page_knockout(page);
    // The page's images are decoded on the pool beside the run, and each `Do` takes its raster
    // when it gets there — waiting for it where the decode is still running, so the list is the
    // one the run alone would have built (ADR 1321). The scope ends only once every decode it
    // started has, which is why the table is closed first: nothing queued is started after the
    // content stream has been read.
    // A large stream is read on many threads where §8.4.2's `Q` lets it be cut (ADR 1880), and
    // as before wherever it cannot.
    let inputs = divide::Inputs::new(document, page, state, presses, fonts, references);
    match interpreter.plan_decodes_ahead(&page.resources, &initial) {
        Some(plan) => {
            rayon::in_place_scope(|scope| {
                scope.spawn(|scope| image::walk_ahead(scope, document, page, &plan));
                divide::read_page(&mut interpreter, &mut reader, &inputs, &initial);
                plan.ahead().close();
            });
            interpreter.end_decodes_ahead();
        }
        None => divide::read_page(&mut interpreter, &mut reader, &inputs, &initial),
    }
    interpreter.leave_ledger_frame();
    // §7.4.1's second half, for a part whose damage the pump met while the page was being
    // drawn: the bytes are on the page and the shortfall is in the report (ADR 0343). The
    // order the two loops find issues in does not matter — `note` collects them into a map
    // and `finished` sorts it.
    for issue in reader.take_issues() {
        interpreter.note(Unsupported::Content { issue });
    }
    // **The seam, and it is here because §12.5.3's pass is the only thing left.** Taken before
    // the annotations rather than after them, and only where Table 167's bit says the page has
    // one whose placement the magnification decides: on every other page the clone below would
    // be a second copy of a list nothing will ever ask to move. `doc/todo/46`, ADR 0777.
    // A page whose *content* the magnification placed is not one the annotation pass alone can
    // re-place, so it keeps no checkpoint: §8.7.3.1's lattice is laid while the content stream
    // runs, and `replace` would put a new magnification's annotations over the old one's tiles
    // (ADR 1080).
    // Where a person is working in the page's annotations, every annotation of it is one to draw
    // again, and the seam is kept whatever the flags say (ADR 11264).
    let checkpoint = (keep.asks_for_the_seam(|| interpreter.any_no_zoom(page))
        && !interpreter.magnified_tiling)
        .then(|| interpreter.checkpoint());
    let (interpretation, drawable) = complete(document, page, base, interpreter);
    (interpretation, drawable, checkpoint)
}

/// §12.5.3's annotation pass and everything the page owes after it.
///
/// Split from [`interpret_into`] because it is exactly what [`replace`] runs a second time: the
/// annotations, and the three answers that are about the *whole* page and therefore cannot be
/// taken before them.
fn complete(
    document: &Document,
    page: &Page,
    base: Transform,
    mut interpreter: Interpreter<'_>,
) -> (Interpretation, bool) {
    // §12.5: an annotation is drawn *over* the page content, and in `/Annots` order, so
    // this pass follows the content stream rather than being folded into it. It is not exempt
    // from the boundary set above — an annotation is displayed content of the page — and it
    // does not have to be told, because the boundary belongs to the list rather than to a mark.
    interpreter.draw_annotations(page, base);
    // The page group closes over the content and the annotations, the two halves of §11.4.7's
    // top-level stack; the guidelines are this reader's and not the page's.
    interpreter.composite_page_knockout(&GraphicsState::initial(base));
    // §14.11.2.2's guidelines, over the annotations too, where a person asked for them (ADR 2440).
    interpreter.draw_guidelines(page, base);
    // Asked once the page is complete, because the condition is about the whole of it: an
    // annotation composites into the page group exactly as the content stream's marks do.
    interpreter.hear_page_blending_space(page);
    interpreter.note_page_blending_space();

    report_glyph_coverage(&mut interpreter);
    report_unhinted_glyphs(document, &mut interpreter);

    // Whether the page may keep the run it was drawn in. A four-component pair answers to
    // every reason `blending_undrawable` names; a grey run answers to one — a group inside
    // that changed the space with something compositing in it.
    let drawable = match interpreter.compositing {
        Compositing::Grey | Compositing::Calibrated(_) | Compositing::Additive(_) => {
            !interpreter.nested_space_departed
        }
        Compositing::Device | Compositing::Luminosity(_) | Compositing::Subtractive(..) => {
            interpreter.blending_undrawable().is_none()
        }
    };
    (finished(document, interpreter), drawable)
}

/// Says, per font this interpretation loaded, which glyphs of a hint-reliant TrueType program
/// were drawn from their stated outlines unhinted because their own instructions failed: each
/// glyph once per font, on the page that first drew it, with the interpreter's reason for the
/// first (`doc/adr/3894`).
///
/// Asked of the fonts once, after the page, and not of each glyph as it is shown: the launch
/// gate's instruction count on `opt_demo.pdf` rose past its band with a check per glyph (ADR 3894
/// has the measurement), and a font outside the family answers here without a lock.
fn report_unhinted_glyphs(document: &Document, interpreter: &mut Interpreter<'_>) {
    let mut notes = Vec::new();
    let keyed = interpreter
        .fonts
        .iter()
        .map(|(key, font)| (Some(key), font));
    let stated = interpreter.stated_fonts.values().map(|font| (None, font));
    for (key, font) in keyed.chain(stated) {
        let Some(Font::Program(program)) = font else {
            continue;
        };
        let failed = program.take_instructions_failed(document);
        let Some(first) = failed.first() else {
            continue;
        };
        let which = match key {
            Some(FontKey::Referenced(id)) => format!("font {id}"),
            Some(FontKey::NullSubstitute) => "the face drawn for a null font".to_owned(),
            None => "a font the resources state directly".to_owned(),
        };
        notes.push(Unsupported::Font {
            detail: format!(
                "{which}: the instructions of glyph {} do not run ({}), so it is drawn from its \
                 outline unhinted; {} glyph(s) of the program are drawn so",
                first.glyph,
                first.reason,
                failed.len()
            ),
        });
    }
    for note in notes {
        interpreter.note(note);
    }
}

/// Says, per font the page showed text through, what its glyph coverage found: glyphs a repair
/// or the evaluator could not draw, and a font that drew nothing.
fn report_glyph_coverage(interpreter: &mut Interpreter<'_>) {
    for (origin, name, coverage) in std::mem::take(&mut interpreter.glyph_coverage).into_named() {
        // The one kind of empty outline with a known reason: a glyph the program's repair could
        // not supply (ADR 0808). Said whether or not the font drew anything else, because a
        // page that shows such a glyph is short of it either way, and said once per font with
        // the count of codes the page lost to it; a repaired program none of whose lost glyphs
        // the page shows reaches neither this nor, on its own, the report below.
        if coverage.lost > 0
            && let Some(shortfall) = &coverage.shortfall
        {
            say_undrawn(
                interpreter,
                (&origin, &name),
                format!(
                    "font /{name}: {shortfall}; {} of the code(s) the page shows through it \
                     reach such a glyph",
                    coverage.lost
                ),
            );
        }
        // A glyph the evaluator refused to run, said on the same terms as the repair's: whatever
        // else the font drew, with the first such glyph named and the evaluator's own reason
        // (ADR 2586).
        if coverage.refused > 0
            && let Some(refusal) = &coverage.refusal
        {
            say_undrawn(
                interpreter,
                (&origin, &name),
                format!(
                    "font /{name}: the evaluator refuses the outline of glyph {} ({}), and {} of \
                     the code(s) the page shows through it reach a refused glyph and are not \
                     drawn",
                    refusal.glyph, refusal.reason, coverage.refused
                ),
            );
        }
        // A glyph refused before the evaluator ran, because its charstring reaches a construction
        // the evaluator draws wrong, and drawn as `.notdef`: said with the defect and its draft
        // (A1264, ADR 4027).
        if let Some(stand_in) = &coverage.stand_in {
            let refused = &stand_in.first;
            say_undrawn(
                interpreter,
                (&origin, &name),
                format!(
                    "font /{name}: glyph {} is refused: {}; {} of the code(s) the page shows \
                     through it draw .notdef in place of such a glyph",
                    refused.glyph, refused.reason, stand_in.codes
                ),
            );
        }
        // A substituted font's codes that what the file states takes to no glyph, said whatever
        // else the font drew: the font's own report says it is drawn from a substitute, and for
        // these codes nothing is drawn, on this machine or any other (ADR 2880).
        if coverage.unreached > 0
            && let Some(first) = &coverage.first_unreached
        {
            let why = match first {
                pdf_font::UnreachedCode::GlyphName(glyph) => format!(
                    "selects the glyph name /{glyph}, which neither the Adobe Glyph List nor the \
                     substitute face's post table reaches (§9.6.5.4)"
                ),
                pdf_font::UnreachedCode::NoGlyphName => {
                    "is given no glyph name by the font's encoding (§9.6.5.1)".to_owned()
                }
            };
            say_undrawn(
                interpreter,
                (&origin, &name),
                format!(
                    "font /{name} is substituted, and {} of the code(s) the page shows through it \
                     reach no glyph by anything the file states, so they are not drawn: the first \
                     {why}",
                    coverage.unreached
                ),
            );
        }
        report_an_empty_font(interpreter, (&origin, &name), &coverage);
    }
}

/// Says of a font that it drew nothing of what the page shows through it, and tells the ledger alone
/// where a substitute face drew only a part.
fn report_an_empty_font(
    interpreter: &mut Interpreter<'_>,
    (origin, name): (&FontOrigin, &str),
    coverage: &text::Coverage,
) {
    // A substitute face that lacks a glyph for some of the characters it is asked for: no report of
    // the page's, because the face is this machine's (ADR 0152), and a mark the page has not
    // all the same, which a caller that keeps the page is told.
    if coverage.uncovered > 0 && coverage.drawn > 0 {
        interpreter.note_undrawn(origin, name, || {
            format!(
                "font /{name} is substituted and the face this machine offers draws none of {} \
                 of the character(s) it is asked for",
                coverage.uncovered
            )
        });
    }
    // A font that drew *nothing* of what it was asked to show. Two ways to get there and one
    // condition: §9.10.2 gave the codes characters and the substitute face has none of them,
    // or the program — embedded or not — answers every code with no outline. Reported per font
    // and only where the count of glyphs drawn through it is zero, which is what keeps a space
    // and a deliberate `.notdef` from being news; see `Interpreter::glyph_coverage`.
    //
    // A report is only as wide as the count it fires on (trap 11): `Coverage::empty` is raised
    // for a code that reached no glyph whether or not §9.10.2 could also *name* it, because a
    // font whose codes reach no glyph *and* no character otherwise draws a blank page with
    // nothing to report it. `text.rs` divides that branch on the glyph (ADR 0520).
    if coverage.drawn > 0
        || coverage.empty == 0
        || coverage
            .lost
            .saturating_add(coverage.refused)
            .saturating_add(coverage.unreached)
            == coverage.empty
    {
        return;
    }
    // A program with no outline anywhere draws nothing for any code by §9.7.6.3's own route
    // — the codes it lacks are given CID 0, and CID 0 is empty too — so the page is what the
    // file states and there is nothing to report. ADR 1411; `LoadedFont::holds_no_outline`.
    if coverage.uncovered == 0 && coverage.outline_free == Some(true) {
        return;
    }
    let detail = if coverage.uncovered > 0 {
        format!(
            "font /{name} is substituted and the face this machine offers draws none of \
             the {} character(s) it is asked for (§9.10.2)",
            coverage.empty
        )
    } else {
        // Why, where the file says why: a descriptor setting both of Table 121's Symbolic and
        // Nonsymbolic flags is what §9.8.2 forbids. ADR 1411.
        let cause = if coverage.both_flags {
            "; its descriptor sets both the Symbolic and the Nonsymbolic flag, which §9.8.2 \
             says shall not both be set, and read as Symbolic its /Encoding is ignored"
        } else {
            ""
        };
        format!(
            "font /{name}'s program has no outline for any of the {} code(s) the page \
             shows through it, so the text it states is not drawn{cause}",
            coverage.empty
        )
    };
    if coverage.described_empty == coverage.empty {
        // The program holds every one of these glyphs and gives it no contour, so no reader
        // draws them.
        interpreter.note(Unsupported::Font { detail });
    } else {
        say_undrawn(interpreter, (origin, name), detail);
    }
}

/// Says in the page's report, and to the ledger where a caller keeps one, that marks of the font
/// `origin`, called `name`, are not drawn.
fn say_undrawn(
    interpreter: &mut Interpreter<'_>,
    (origin, name): (&FontOrigin, &str),
    detail: String,
) {
    interpreter.note_undrawn(origin, name, || detail.clone());
    interpreter.note(Unsupported::Font { detail });
}

/// The passes a finished page's list takes once nothing more is drawn onto it.
///
/// §11.4.7's conversion out of a one-component page group whose component leaves through
/// a curve, stated on the list for the backend to apply before the medium. Here rather
/// than in `interpreted` so that `replace` — which rebuilds the list from a checkpoint
/// under the same compositing — states it again.
fn settle_finished_list(
    list: &mut DisplayList,
    readings: Readings,
    transfers: pdf_render::TransferBuilder,
    compositing: &Compositing,
) {
    // §11.4.6's seals, made where a scope painted under both readings of §11.6.4.3's `/AIS`,
    // come off every command that did not become a direct element of a knockout group — the
    // only place `Command::Shaped` may stand (`transparency::unseal_list`, ADR 1319).
    if readings.sealed() {
        transparency::unseal_list(list);
    }
    // §11.7.4.3's special overprinting blend mode, asked of the finished list for the reason
    // `noninvertible_marks` is asked of it in `finished`: `Interpreter::overprint_blend` answers once
    // per painting operator and per part, before the operator knows whether that part marks
    // the page, and a group that gives up its own colour space runs its content again with
    // what the first run drew thrown away. Both leave a chosen mode behind with no command
    // under it, and a backend that refuses the list by name would then refuse a page for a
    // mark that is not on it. One walk over what is actually here settles it, and it is taken
    // only where the mode was chosen. ADR 1181.
    list.settle_overprinting();
    // §11.7.5.2's channel, where any mark on the page carried a function. `None` on every page
    // that states none, which is what leaves those pages rasterising exactly as before.
    if let Some(channel) = transfers.finish() {
        list.set_transfers(channel);
    }
    match compositing {
        Compositing::Calibrated(route) => list.set_grey_curve(route.curve().clone()),
        Compositing::Additive(route) => list.set_colour_cube(route.cube().clone()),
        Compositing::Device
        | Compositing::Luminosity(_)
        | Compositing::Grey
        | Compositing::Subtractive(..) => {}
    }
}

/// §14.9.2.3's default for everything in the file, and the only one of §14.9's entries with a
/// document-wide statement: read once per page rather than per section — and not at all for a page
/// with nothing to say, which is the whole reason a document's language is wanted: it is the
/// language of the text, and there is none.
fn page_language(
    document: &Document,
    text: &str,
    described: &[crate::accessibility::Described],
) -> Option<String> {
    let has_text = !text.is_empty() || !described.is_empty();
    has_text
        .then(|| crate::structure::document_language(document))
        .flatten()
}

/// Turns the interpreter's accumulated state into what a caller reads.
///
/// Split out because it is bookkeeping rather than interpretation, and because `interpret_with`
/// is held to a hundred lines.
fn finished(document: &Document, mut interpreter: Interpreter<'_>) -> Interpretation {
    interpreter.settle_list_charge();
    // The bound is asked every `CHECK_EVERY` operators and the presses join it at admission only,
    // so a page can end past it by what a few dozen operators added; the last asking is made here,
    // with everything charged, and a page that ends past the bound says so (ADR 2532).
    interpreter.list_past(0);
    // Each font's word gaps, read off every step the page showed (ADR 1515) — before anything
    // below reads a range of the text.
    interpreter.settle_word_gaps();
    let (mut unsupported, repaired) = interpreter.unsupported.into_parts();
    if interpreter.text_operations > 0 {
        unsupported.push(Unsupported::Text {
            operations: interpreter.text_operations,
        });
    }
    // ISO 32000-2 §8.5.2.1's "an error shall be generated", raised once per page with the number
    // of segments it covers rather than once per operator: the condition repeats along a run, and
    // what a reader can act on is that the page is short of geometry, not which `c` it was.
    if interpreter.segments_without_a_current_point > 0 {
        unsupported.push(Unsupported::UndefinedCurrentPoint {
            segments: interpreter.segments_without_a_current_point,
        });
    }
    // ISO 32000-2 §8.3.4 NOTE 3's noninvertible matrix, asked of the finished list rather than
    // at each of the six places a mark is pushed: the condition is a property of the command
    // and one walk cannot miss a route. See [`Unsupported::NoninvertibleMatrix`] for why this
    // is a report and not a refusal, and `pdf_render::DisplayList::noninvertible_marks` for
    // what makes such a mark absent whatever any backend does.
    // §10.7.4's mark for a fill its matrix carried onto a line, restated before the count below so
    // that what the count names is what no backend draws (`doc/todo/11` item 8, ADR 1348).
    interpreter.list.restate_collapsed_marks();
    let noninvertible = interpreter.list.noninvertible_marks();
    if noninvertible > 0 {
        unsupported.push(Unsupported::NoninvertibleMatrix {
            commands: noninvertible,
        });
    }
    unsupported.sort_unstable();
    let language = page_language(document, &interpreter.text, &interpreter.described);

    let mut list = interpreter.list;
    settle_finished_list(
        &mut list,
        interpreter.readings,
        interpreter.transfers,
        &interpreter.compositing,
    );

    // §14.8.2.2.2's second sentence, last of all because it is the *complement* of every route
    // into the structure tree and every one of them has to have been recorded first.
    let mut artifacts = interpreter.artifacts;
    if interpreter.tagged.is_some() {
        by_absence(
            &interpreter.text,
            &interpreter.marked,
            &interpreter.object_items,
            &mut artifacts,
        );
    }

    // Every pass over the finished list has run, so a command handed over and taken back since is
    // found here or nowhere (ADR 1855).
    if let Some(parts) = &interpreter.hand_over {
        parts.conclude(&mut list);
    }
    // A run carrying spot planes hands `separate` what its marks painted without one; the lists
    // themselves are the runs' own display lists, put together there.
    let separation = (!interpreter.compositing.spots().is_empty()).then(|| {
        crate::colourants::Separation::new(
            interpreter.compositing.spots().names().to_vec(),
            0,
            interpreter.without_a_plane.into_iter().collect(),
        )
    });

    let (hidden_objects, hidden_identifiers) = interpreter.met_objects.hidden();
    Interpretation {
        display_list: list,
        // §12.5.3's `NoZoom` annotations, and §8.7.3.1's lattice: the two things that make this
        // page's marks a function of the magnification, which is the one question this answers.
        view_dependent: interpreter.view_dependent || interpreter.magnified_tiling,
        unsupported,
        repaired,
        presses_named: interpreter.presses.named(),
        separation,
        text: interpreter.text,
        list_bytes: interpreter.list_budget.charged(),
        resident: {
            let mut lines = interpreter.resident.own_lines(
                interpreter.list_budget.charged(),
                interpreter
                    .presses
                    .bytes_held()
                    // not a repair: a poisoned table of this reader's own is reported where it is
                    // met, and its figure is read as nothing, as `list_past` reads it.
                    .unwrap_or(0)
                    .saturating_add(interpreter.shadings.mesh_bytes_held()),
            );
            lines.state_stacks = interpreter.resident.states_peak();
            lines
        },
        operators: interpreter.operations,
        form_entries: interpreter.form_entries,
        glyphs: interpreter.glyphs,
        codes_without_a_glyph: interpreter.codes_without_a_glyph,
        codes_reaching_a_blank_glyph: interpreter.codes_reaching_a_blank_glyph,
        codes_without_a_vertical_form: interpreter.codes_without_a_vertical_form,
        codes_without_a_character: interpreter.codes_without_a_character,
        described: interpreter.described,
        structure_deferred: interpreter.structure_deferred.get(),
        artifacts,
        marked: interpreter.marked,
        objects: interpreter.object_items,
        hidden_objects,
        hidden_identifiers,
        inferred_separators: interpreter.inferred_separators,
        associated_files: interpreter.associated,
        measured_xobjects: interpreter.measured_xobjects,
        language,
        text_layer: interpreter.text_layer,
        glyph_marks: interpreter.glyph_marks,
        image_marks: interpreter.image_marks,
        tiled_fills: interpreter.tiled_fills,
        unmarked_glyphs: interpreter.unmarked_glyphs,
        colour_marks: interpreter.colour_marks,
        colours_in_srgb: interpreter.colours_in_srgb,
        annotations: interpreter.annotation_marks,
        functions: crate::function::Watched::default(),
    }
}

impl Interpreter<'_> {
    /// The operator loop's periodic check, past the list's budget: the window's figure, and the
    /// next part of the list where this run hands it over and a part is due (ADRs 1811, 1855).
    ///
    /// Only the page's own `/Contents` answers `reader.progress()`, so a form, a pattern cell or
    /// a glyph run inside the page publishes nothing and hands nothing over: a part is cut only
    /// between two of the page's own operators. `outside_text` is the loop's word that no text
    /// object is open, whose glyphs §9.3.6's clip or §9.3.8's knockout may yet gather.
    pub(super) fn publish_progress(
        &mut self,
        reader: &reader::ContentReader<'_>,
        outside_text: bool,
    ) {
        crate::progress::publish(self.operations, || reader.progress());
        if let Some(parts) = &self.hand_over
            && reader.progress().is_some()
        {
            parts.offer(&mut self.list, outside_text);
        }
    }
}

/// Appends ISO 32000-2 §14.8.2.2.2's artifacts by absence to what the page already declared.
///
/// Three routes into the structure tree have to be subtracted before the complement means
/// anything: a sequence the producer identified with an `/MCID` (§14.7.5.2), an object whose own
/// `/StructParent` makes it a content item — an annotation, or a form or image `XObject` drawn by
/// `Do`, both §14.7.5.3's and Table 359's — and the artifacts the producer declared outright. Called only for a document that claims §14.8 applies to it — see
/// [`Interpreter::tagged`] — and [`crate::structure::artifacts_by_absence`] carries the reading.
fn by_absence(
    text: &str,
    marked: &[MarkedSpan],
    objects: &[ObjectSpan],
    artifacts: &mut Vec<ArtifactSpan>,
) {
    let included: Vec<std::ops::Range<usize>> = marked
        .iter()
        .map(|span| span.range.clone())
        .chain(artifacts.iter().map(|span| span.range.clone()))
        .chain(objects.iter().map(|span| span.range.clone()))
        .collect();
    artifacts.extend(
        crate::structure::artifacts_by_absence(text, &included)
            .into_iter()
            .map(|range| ArtifactSpan {
                range,
                // The clause's own words for this case are "even when not enclosed in a
                // marked-content sequence", so there is no property list and nothing for
                // Table 363 to have said.
                artifact: crate::structure::Artifact::default(),
                found: ArtifactSource::Absence,
            }),
    );
}

/// The page's extent as it is displayed: after §7.7.3.3's `/Rotate`, and in `/UserUnit`s.
///
/// A rotated page swaps its extents, so this is not [`Page::width`] and [`Page::height`].
///
/// Public because a viewer needs it *before* there is a display list to read it from: fitting a
/// page to a window is what decides the scale to interpret it at, and asking the other way round
/// would interpret every page twice.
#[must_use]
pub fn displayed_size(page: &Page) -> Size {
    // §7.7.3.3 Table 31's `/UserUnit` is "the size of default user space units, in multiples
    // of 1/72 inch", so a page's extent *in the units a device resolution is stated in* is
    // its crop box scaled by it. Applying it here and in `base_transform` — rather than
    // asking every caller to multiply the scale it passes `TargetSpec::for_page` — keeps it
    // where the page's geometry already lives, and keeps the display list's own coordinates
    // in seventy-seconds of an inch whatever the file says a unit is.
    let unit = page.user_unit;
    let (width, height) = (page.width() * unit, page.height() * unit);
    if page.rotate == 90 || page.rotate == 270 {
        Size::new(height, width)
    } else {
        Size::new(width, height)
    }
}

/// Maps a point in the **display list's** space back to default user space.
///
/// The inverse of the transform every page is drawn under, which is what a caller needs to turn
/// a click into a place in the document: §12.5.2 states an annotation's `/Rect` "in default user
/// space units", and §7.7.3.3's `/Rotate` and `/CropBox` are exactly what stand between that and
/// a pixel. Returns `None` for a page whose transform is degenerate, which a zero-sized crop box
/// would produce.
///
/// **The display list's space is not the raster's.** PDF's y axis points up and a raster's points
/// down, and the flip between them belongs to [`pdf_render::TargetSpec::for_page`] rather than to
/// the page — see [`base_transform`]. A caller holding a pixel position therefore subtracts it from
/// the page's height *in the same units* before calling this, which is what `viewer-core` does; one
/// that did not was mirroring every click about the middle of the page. ADR 0118.
#[must_use]
pub fn user_space_at(page: &Page, x: f32, y: f32) -> Option<(f32, f32)> {
    let point = base_transform(page).invert()?.apply(Point::new(x, y));
    Some((point.x, point.y))
}

/// Maps a point in default user space into the page's own space.
///
/// [`user_space_at`]'s forward direction, and the same caution applies in reverse: what comes
/// back is the display list's space, whose y still points **up** from the bottom of the page.
/// §12.3.2.2's destinations are the caller this exists for — Table 149 states its coordinates
/// "in the default user space" and a viewer has to put them somewhere on a raster.
#[must_use]
pub fn page_space_at(page: &Page, x: f32, y: f32) -> (f32, f32) {
    let point = base_transform(page).apply(Point::new(x, y));
    (point.x, point.y)
}

/// Builds the transform from PDF user space to the page's own space.
///
/// Two things fold in here. The crop box may not start at the origin, so content is
/// translated by its lower-left corner; and `/Rotate` turns the page, which is a rotation
/// plus a translation to bring the result back into positive coordinates.
///
/// # Which way `/Rotate` turns, and the sign that has to be got right
///
/// ISO 32000-2 §7.7.3.3 Table 31 defines the entry as
///
/// > The number of degrees by which the page shall be rotated clockwise when displayed or
/// > printed.
///
/// **Clockwise as displayed.** This space is not the display's: page space keeps PDF's y-up
/// axis and [`pdf_render::TargetSpec::for_page`] does the flip to a raster's y-down one. A
/// turn that is clockwise on the screen is therefore a *negative* rotation here, and each
/// matrix below is that rotation composed with the translation that puts the page back in
/// the positive quadrant. Writing them out for `/Rotate 90`, where `H` is the unrotated
/// height: the rotation takes `(x, y)` to `(y, -x)`, and adding `H'` — the rotated page's own
/// height, which is the unrotated *width* — gives `(y, W - x)`.
///
/// Getting the sign wrong is invisible to everything except a picture: with 90 and 270
/// exchanged every rotated page comes out turned by 180°, and a page that is upside down still
/// has the right ink in the right *quantity*, so no metric in this tree can see it.
/// `rotation_turns_the_page_clockwise_as_displayed` pins all four angles.
/// The map from a page's default user space to the display list's own coordinates.
///
/// [`base_transform`] under a name a caller outside this module can say, and it is public for
/// one reason: **an edit has to go the other way**. Every geometry this crate answers with —
/// [`Placed::quad`], a selection's shapes — is in the display list's space, and §12.5.6.10's
/// `/QuadPoints` is defined in default user space, so a host authoring an annotation from a drag
/// composes this transform's inverse. `pdf_render::Transform::invert` is the other half.
#[must_use]
pub fn page_transform(page: &Page) -> Transform {
    base_transform(page)
}

/// §14.11.2.1's boundary for this page, in the display list's own space.
///
/// ISO 32000-2 §14.11.2.1, and it is a `shall`:
///
/// > The crop box defines the region to which the contents of the page shall be clipped
/// > (cropped) when displayed or printed. Unlike the other boxes, the crop box has no defined
/// > meaning in terms of physical page geometry or intended use; it merely imposes clipping on
/// > the page contents.
///
/// [`Page::clip_box`] and not [`Page::crop_box`], because §12.2's `/ViewClip` names which of
/// §14.11.2's five boxes a screen clips to and Table 147 defaults it to `CropBox`: the two are
/// the same rectangle for every document that states no preference, and where they differ the
/// preference is what the clause defers to.
///
/// `base` maps default user space into the list's, which for every page is a translation, a
/// quarter turn and a scale — so a rectangle stays a rectangle and two opposite corners carry
/// it. [`Rect::from_corners`] orders them, which is what §7.9.5 requires anyway: a rectangle's
/// corners "can be given in any order".
fn content_clip(page: &Page, base: Transform) -> Rect {
    let [x0, y0, x1, y1] = page.clip_box;
    Rect::from_corners(
        base.apply(Point::new(x0, y0)),
        base.apply(Point::new(x1, y1)),
    )
}

/// The transform the interpreter starts a page under: default user space to the display
/// list's own coordinates, §8.3.2.3 and §7.7.3.3 Table 31's `/UserUnit` and `/Rotate`.
///
/// The initial value of the current transformation matrix for [`interpret`], so a point read
/// from the file in default user space and a quadrilateral in [`crate::content::Placed::quad`]
/// are in one space once this has been applied — which is what a caller comparing a region
/// stated in user space against where glyphs landed needs (redaction, §12.5.6.23).
#[must_use]
pub fn base_transform(page: &Page) -> Transform {
    let shift = Transform::translate(-page.display_box[0], -page.display_box[1]);
    let (width, height) = (page.width(), page.height());

    let rotation = match page.rotate {
        // (x, y) -> (y, W - x). The rotated page is `height` wide and `width` tall.
        90 => Transform::new(0.0, -1.0, 1.0, 0.0, 0.0, width),
        // (x, y) -> (W - x, H - y).
        180 => Transform::new(-1.0, 0.0, 0.0, -1.0, width, height),
        // (x, y) -> (H - y, x).
        270 => Transform::new(0.0, 1.0, -1.0, 0.0, height, 0.0),
        // 0, and anything that normalised to it.
        _ => Transform::IDENTITY,
    };

    // `/UserUnit` last, because the rotation's translations are stated in the page's own
    // units and scaling before them would move the page off its own origin.
    shift
        .then(rotation)
        .then(Transform::scale(page.user_unit, page.user_unit))
}

/// Which of §11.4.6's two initial backdrops a knockout group composites its elements with.
///
/// > A knockout group may be isolated or non-isolated; that is, isolated and knockout are
/// > independent attributes. A non-isolated knockout group composites its topmost enclosing
/// > element with the group's backdrop. An isolated knockout group composites the element with
/// > a transparent backdrop.
///
/// A kind rather than a flag, because every site that states what an element of such a group
/// composites onto needs both answers and not one — see [`Interpreter::enclosing_knockout`]
/// and ADR 1265.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KnockoutKind {
    /// §11.4.5's transparent initial backdrop, reached by Table 145's `/I true` on the knockout
    /// group itself and by §11.4.6's NOTE 6 where that group is in turn a direct element of one
    /// whose initial backdrop is transparent.
    Isolated,
    /// The backdrop the group is painted over, which is what `render-cpu` retains beside the
    /// accumulation and hands each element a private clone of (ADR 0327, ADR 1256).
    NonIsolated,
}

/// Interpreter state for one page.
#[expect(
    clippy::struct_excessive_bools,
    reason = "three independent facts about the run in progress — whether the page is being \
              interpreted for a view, whether an uncoloured pattern's cell is running, and \
              whether §11.6.4.3's /AIS has been seen. They are not a configuration a caller \
              passes and grouping them would put three unrelated questions behind one name"
)]
struct Interpreter<'a> {
    document: &'a Document,
    /// The page object being read, which is where a repair in its `/Contents` is logged
    /// ([`Interpreter::record_repair`], ADR 3541).
    page_id: Option<ObjectId>,
    list: DisplayList,
    /// Keyed so that a page drawing the same unsupported image a thousand times reports it
    /// once rather than flooding the diagnostics — and a repeat costs a lookup (ADR 1521).
    unsupported: report::Notes,
    /// How many times [`Interpreter::note`] has been called, **before** the map deduplicates.
    ///
    /// Not a count of reports and never printed as one: [`Self::unsupported`] is keyed so that a
    /// page refusing the same image a thousand times reports it once, and a *position* in that
    /// stream is what [`marked::OpenSequence`] needs — a page whose second refusal of `/Im0`
    /// falls inside a different structure element than its first must attribute one to each, and
    /// the map's length would have moved only for the first. Monotonic, so a sequence's opening
    /// value and the value at its `EMC` bracket exactly what it enclosed.
    notes_raised: usize,
    text_operations: usize,
    /// Segment operators refused for having no current point; see
    /// [`Unsupported::UndefinedCurrentPoint`]. Counted rather than noted per occurrence for the
    /// same reason `text_operations` is: `issue6342.pdf` states thirteen of them on one page.
    segments_without_a_current_point: usize,
    /// Per font, what the page's codes got out of its program. Drained into one report
    /// per font at the end of the page.
    ///
    /// **The condition is "drew none", and it was narrowed to that by measurement.** Reporting
    /// every code a substitute cannot draw named 13 corpus documents, most of which draw
    /// nearly all of their text — `noembed-eucjp.pdf` draws あいうえお and misses one
    /// character — and each report costs the oracle a judged page (trap 11). A substitute that
    /// draws *nothing* is the case where a page is blank and nobody is told, which is
    /// `issue8372.pdf`, and it is the same condition the simple-font path applies at load time:
    /// "the face draws none of the codes the document declares".
    glyph_coverage: FontAccounts,
    /// Glyphs that marked the page; see [`Interpretation::glyphs`].
    glyphs: usize,
    /// Codes shown that reached no glyph; see `Interpretation::codes_without_a_glyph`.
    codes_without_a_glyph: usize,
    /// Codes shown that reached an empty glyph; see
    /// `Interpretation::codes_reaching_a_blank_glyph`.
    codes_reaching_a_blank_glyph: usize,
    /// Codes drawn whose vertical form the substituted face lacked; see
    /// `Interpretation::codes_without_a_vertical_form`.
    codes_without_a_vertical_form: usize,
    /// Codes shown that §9.10.2 could not name; see
    /// `Interpretation::codes_without_a_character`.
    codes_without_a_character: UnnamedCodes,
    /// Operators dispatched so far, over every stream this run has read — counted after the
    /// operands, where §7.8.2's grammar puts the operator (ADR 0306).
    ///
    /// **A figure, and never a budget** (ADR 1809). It is how far a run has got, which is what the
    /// window's progress is drawn from and what `examples/content_budget_census` counts; it refuses
    /// nothing, because what a count bounds is time, and **a count is not a cost** — one `sh` can
    /// paint the whole page and one `Do` can run a form a million operators long. It also paces
    /// the list's budget, asked every few dozen of these (`list_budget::CHECK_EVERY`).
    ///
    /// What it was a budget for has a bound of its own in the unit of the work: the top-level
    /// stream's length is Table 31's `Limits::max_stream_len`, which every token spends at least a
    /// byte of; what a run keeps, however many times it re-reads a stream, is `MAX_LIST_BYTES`; a
    /// tiling's sites are `MAX_TILE_COPIES` and `MAX_JOINED_SEGMENTS`; and how deep streams nest is
    /// `MAX_FORM_DEPTH`. What is left is a run that re-reads a stream which keeps nothing — the time a document's author
    /// chose, which the person stops (ADR 0657, ADR 0241). The project owner's A1 drawing, which an
    /// operator budget cut at four million and then admitted at forty (ADR 1808), states
    /// 28 992 250 and is drawn whole by no figure at all.
    operations: usize,
    /// How many nested content streams [`Interpreter::run`] has entered, of every kind, each
    /// placement once.
    ///
    /// The one count that can refuse a page, and only where the host stated an allowance
    /// ([`crate::view::ViewState::form_entry_allowance`]): what it bounds is the work a fan-out
    /// of streams that keep nothing costs, which [`Self::operations`]' reasons leave to a person,
    /// and a host with no person has asked to bound (ADR 6709). Where no allowance is stated it is
    /// a figure, [`Interpretation::form_entries`].
    form_entries: u64,
    /// How often this page has begun a stream inside itself, each time in another state, which is
    /// bounded for the page ([`closed_chain::Rounds`], ADR 10506).
    rounds: closed_chain::Rounds,
    /// Edge tests spent proving which sites of a tiling its fill can reach; see
    /// [`Interpreter::MAX_REACH_SCAN`], which is the page-wide bound on this.
    reach_scanned: usize,
    /// Bytes charged to [`Self::list`], against `list_budget::MAX_LIST_BYTES` (ADR 1507).
    list_budget: list_budget::ListBudget,
    /// The page's resident account beside the list's line: its rasters, fonts and saved states
    /// (ADR 4485, `resident`).
    resident: resident::Resident,
    /// Which forms a `Do` need not read, decided once each for this interpretation (ADR 4075,
    /// ADR 4076). A cache of answers that depend on the document alone, so it is not part of a
    /// checkpoint: a piece that starts without it decides the same forms the same way.
    forms: markless::FormVerdicts,
    /// The content of each page imported by §8.10.4, by the supplied document's address and the page's
    /// index: read once, and held so that its address says which page it is for as long as this
    /// interpretation asks whether a stream is inside itself ([`closed_chain`]).
    imported_pages: std::collections::HashMap<(usize, usize), Arc<[u8]>>,
    /// Fonts already loaded during *this* interpretation, by the object each dictionary is.
    ///
    /// A page names the same font on every `Tf`, and parsing a font program is expensive,
    /// so this is what keeps text rendering from being dominated by font loading.
    ///
    /// Keyed by the font's object identity rather than its resource name, because a name
    /// conflates a page's `/F1` with a form's (ADR 0115). See [`FontKey`].
    ///
    /// It holds a *failure* as well as a font, which [`Self::across`] deliberately does not.
    fonts: BTreeMap<FontKey, Option<Font>>,
    /// Those a resource dictionary states directly, by what it states and by whether a stream
    /// nothing can name selected them ([`Self::stated_font`]).
    stated_fonts: BTreeMap<(Arc<[u8; 32]>, bool), Option<Font>>,
    /// The `/DA` fonts §12.7.4.3's layouts loaded for the annotations drawn so far, so that a
    /// page of fields set in one face loads it once rather than once a field (ADR 1956) — and
    /// once for the appearance's `Tf` as well, which finds it in [`Self::across`] (ADR 1974).
    layout_fonts: crate::variable_text::LayoutFonts<'a>,
    /// Fonts loaded out of this document by an *earlier* interpretation, where the caller kept
    /// them (§9.6, ADR 0710).
    ///
    /// Empty and unshared for every caller that does not, which is [`interpret`] and
    /// [`interpret_with`] — those build one per call, so the two runs of §11.4.7's subtractive
    /// pair below share a cache and nothing else does.
    ///
    /// `None` while §8.10.4's imported page is being drawn, and that is the whole reason it is
    /// an `Option`: a [`FontCache`] is bound to one document's bytes and *empties itself* when
    /// another arrives, so a page that imported would clear the cache the containing document
    /// shares with every other page of itself. See [`Interpreter::enter_imported`].
    across: Option<&'a FontCache>,
    /// Maps the default user space of the content stream now running to page space.
    ///
    /// ISO 32000-2 §8.7.2 places a pattern against "the default coordinate system of the
    /// pattern's parent content stream", not against the transform in force where the pattern
    /// is used, so this is kept for patterns and must not be confused with the current
    /// transform. It is the page's default space while the page runs, and every nested stream
    /// swaps in its own for its run: a form's `Do`, an annotation appearance, a tiling cell, a
    /// soft mask's group, an imported page and a Type 3 glyph description (ADR 3653).
    base: Transform,
    /// The parameters ISO 32000-2 §11.6.7 hands a shading pattern selected in the content stream
    /// now running — the graphics state it *began* with, not the one at the `scn`.
    ///
    /// Scoped exactly like [`Self::base`] and for the same sentence: the pattern matrix maps to
    /// "the default coordinate system of the pattern's parent content stream" (§8.7.2), and
    /// §11.6.7 says the same of black point compensation, the rendering intent and §10.7.3's
    /// smoothness. See [`PatternInitial`].
    pattern_initial: PatternInitial,
    /// The page's extent, used to bound a shading painted by `sh`.
    page: Size,
    /// §7.8.3's resource dictionary of the page, with what §7.7.3.4 inherits already in it.
    ///
    /// What a form `XObject` or a Type 3 font stating no `/Resources` of its own is read
    /// against — **the page's, and not the stream that invoked it**, which are the same
    /// dictionary until a form is nested in a form. §7.8.3's last bullet names "the resource
    /// dictionary of the page on which they are used", and Table 110's `/Resources` cell says
    /// the same of a Type 3 font. Kept here rather than threaded through every `run`, because
    /// it is one dictionary per interpretation and every nested stream inherits the same one.
    ///
    /// Owned only while §8.10.4's imported page is being drawn, where the page is another
    /// document's and there is no `&'a Page` to borrow it from.
    page_resources: Arc<Dictionary>,
    /// Shadings already built, by the object that states them (§8.7, ADR 0069).
    ///
    /// A page paints one shading object many times — a pattern under every cell of a chart,
    /// an `sh` inside a form invoked per data point — and the colours it carries are the
    /// same every time. This is what keeps `Function::parse` from running once per painting
    /// operation; `shading::Cache` has the measurement and the one case it refuses.
    shadings: crate::shading::Cache,
    /// A resource **category table** — `/ExtGState`, `/Font`, `/XObject` — that a resource
    /// dictionary states as an indirect reference, resolved once per object.
    ///
    /// # Why this exists
    ///
    /// A page that states one `/ExtGState` entry per `gs` operator asks for the table once per
    /// operator, and `Document::get` answers each time through the document's cache lock.
    /// `1284722.pdf` from the `SafeDocs` corpus is that page — **26 414 entries and 26 414 `gs`
    /// operators** — and its fetches were 57% of its interpretation's instructions while each was
    /// a deep copy (`doc/todo/03`). The table's map is shared (ADR 4413), so a fetch is a lock and
    /// a reference count, and this memo keeps even that to once per table.
    ///
    /// Keyed by [`ObjectId`] because that is what identifies the table: two resource
    /// dictionaries naming the same object name the same table, and a reference is the only
    /// thing that says so. A *direct* table needs no entry here at all — it is already in
    /// hand, and [`Interpreter::resource_entry`] reads it in place.
    ///
    /// It holds one handle per distinct resource table the page's forms reach, each sharing the
    /// document's own map.
    resource_tables: std::cell::RefCell<BTreeMap<ObjectId, Dictionary>>,
    /// An `ICCBased` colour space a `cs` or `CS` operator names, parsed once per stream.
    ///
    /// # Why only this one shape
    ///
    /// `ColourSpace::parse` is a pure function of the object *and* the resource dictionary in
    /// force — §8.6.5.1 resolves a name through it, and an `Indexed` space's base may be one —
    /// so a space cannot in general be remembered by the object alone. `[/ICCBased <stream>]`
    /// can: its whole content is the stream, §8.6.5.5 states nothing about it that a resource
    /// dictionary could change, and the stream's [`ObjectId`] identifies it exactly.
    ///
    /// # What it is worth
    ///
    /// The parse **inflates the profile and reads its tables**, and a page that sets the same
    /// space per mark pays that per mark. `3129278.pdf` from the `SafeDocs` corpus is 1052
    /// shading fills each preceded by its own `cs`, and 95% of its 380 G interpretation
    /// instructions were inside `ColourSpace::parse_at` — 78% of the page in `zlib` and 17%
    /// in `icc::Profile::parse` — for one profile it read 1053 times.
    ///
    /// Keyed by [`Interpreter::cmyk_group`]'s profile as well, for the one case the stream does
    /// not decide: a profile that does not parse is its `/Alternate`, which §11.7.2 can redefine
    /// (`Interpreter::cmyk_group_identity`).
    icc_spaces: icc_spaces::IccSpaces,
    /// Every other space a `cs` or `CS` names, by the resource dictionary it was named in; the
    /// module says what the key is and what it buys (ADR 10123).
    named_spaces: named_spaces::NamedSpaces,
    /// §11.6.5.2's soft masks already read for the device to place (§10.7.4).
    ///
    /// The same argument as [`Self::shadings`], and the same shape: a page draws one
    /// `XObject` many times and its mask's samples do not depend on where.
    /// `crate::image::MaskCache` carries the measurement.
    image_masks: crate::image::MaskCache,
    /// §8.9.5's base rasters already decoded, so that one `XObject` drawn many times is
    /// decoded once.
    ///
    /// The same shape as [`Self::image_masks`] and a harder key: a mask's every input is the
    /// mask object's own, while a base image's raster depends on the resource dictionary in
    /// force, the fill colour and what the samples are composited into as well as on the
    /// stream. `crate::image::RasterCache` states what the key claims and carries the
    /// measurement.
    image_rasters: crate::image::RasterCache,
    /// Repeated solid paints share conversion work, but never the mark's current alpha.
    solid_colours: colour::SolidColours,
    /// §14.7.5.4's structural parent tree for this page, empty for most documents.
    ///
    /// Read once when the page is interpreted, because the lookup it answers — a
    /// marked-content identifier to its structure element — happens per `BDC` and the tree is
    /// a number tree walk. 87 of the 974 corpus documents have a structure tree at all.
    structure: Arc<crate::structure::ParentTree>,
    /// What §14.9.2.3's `/Lang` and §14.9.4's `/ActualText` come to over each structure element
    /// a marked-content sequence has named, so that each ancestor is fetched once (ADR 3261).
    ///
    /// Keyed by object identity, so it is one document's: an imported page sets it aside.
    enclosing: std::cell::RefCell<crate::structure::EnclosingMemo>,
    /// The same tree for each *other* content stream that stated a `/StructParents` of its own.
    ///
    /// §14.7.5.4 gives every content stream holding structure content items its own entry, so a
    /// form `XObject` has a parent tree of its own and a page drawing it many times reads that
    /// entry many times. Keyed by the object the stream is, which is what makes two `Do`s of one
    /// form the same stream. Empty for every document with no structure inside a form, which is
    /// almost all of them.
    stream_structures: BTreeMap<ObjectId, Arc<crate::structure::ParentTree>>,
    /// The colour space the document's output intent describes, if it has one.
    ///
    /// ISO 32000-2 §14.11.5: an output intent's `/DestOutputProfile` is "an ICC profile
    /// stream defining the transformation from the PDF document's source colours to
    /// output device colourants". §8.6.5.7 NOTE 3 names it as the one thing in a PDF that
    /// can say how its device colours are calibrated, so it is what a device space means
    /// when nothing nearer to hand says otherwise.
    output_intent: Option<ColourSpace>,
    /// What reading [`Self::output_intent`]'s profile, or one passed over for it, had to say: said
    /// where a colour it decides is painted ([`Self::hear_the_intent`], ADR 10523). Empty for every
    /// sound document.
    of_the_intent: Vec<crate::output_intent::News>,
    /// What `DeviceGray` means beside [`Self::output_intent`]: the press's black ink alone where
    /// the intent is a CMYK profile (§10.3.2 and §14.11.5, ADR 2765), the assumed press's black
    /// ink alone on §10.8.3's simulated press of a page with no such intent (ADR 3655), and this
    /// reader's grey everywhere else. Decided with the intent, from the same selection
    /// (`colour::output_intent_reading`).
    grey: crate::colour::GreyReading,
    /// The `ICCBased` CMYK blending space §11.7.2 redefines `DeviceCMYK` to be where the
    /// content now being run is painted, nearest isolated group or page first, or `None` where
    /// no such group or page encloses it.
    ///
    /// A scope rather than a value: `Interpreter::group_commands` and
    /// `Interpreter::enter_mask_compositing` replace it for a group's runs and it is put back
    /// after, and it starts at the page's own group's (`transparency::page_cmyk_group`). ADR 2012.
    cmyk_group: Option<ColourSpace>,
    /// The page's text, accumulated as the glyphs are placed.
    text: String,
    /// §14.9's accessibility spans over [`Self::text`], pushed as each section closes.
    described: Vec<crate::accessibility::Described>,
    /// The structure elements whose `/ActualText` this page's readback already carries, so that
    /// §14.9.4's substitution for an element's enclosed content is made once.
    replaced_elements: ElementsMet,
    /// The structure elements whose `/Alt` or `/E` this page's speech already carries, so that
    /// §14.9.3's description — "a complete (or whole) word or phrase substitution for the current
    /// element" — is spoken once over all the element encloses (ADR 3625).
    described_elements: ElementsMet,
    /// Whether a marked-content sequence named a structure element whose §14.9 statements this
    /// reading left unread, under [`crate::view::ViewState::set_structure_deferred`]: what makes
    /// [`Interpretation::structure_deferred`]. A cell because [`Self::accessibility`] reads.
    structure_deferred: std::cell::Cell<bool>,
    /// §14.8.2.2's artifact spans, in the order their sections closed.
    artifacts: Vec<ArtifactSpan>,
    /// §14.7.5.2's marked-content spans, in the order their sections closed.
    marked: Vec<MarkedSpan>,
    /// §14.7.5.3's object content items on this page: [`Interpretation::objects`].
    ///
    /// One entry per `Do` of a form or image `XObject`, and per annotation whose appearance stream
    /// read back anything, whose own `/StructParent` makes it a content item of a structure
    /// element. Neither carries an `/MCID` of its own, so this is the only route by which
    /// §14.8.2.2.2's "all page content as well as annotations" can say such an object's text *is*
    /// in the tree — and without it every widget's value on a tagged form, and every form a tree
    /// names by `OBJR`, would be classified an artifact by absence.
    object_items: Vec<ObjectSpan>,
    /// Every object a content item can name that this page met, and whether it was ever shown;
    /// [`Interpretation::hidden_objects`] is what was not.
    met_objects: skipped::MetObjects,
    /// The structure tree, for a document that claims §14.8's rules apply to it.
    ///
    /// `Some` only where the catalog's `/MarkInfo` states `/Marked true` — §14.8.1 makes that "a
    /// mark information dictionary … with a value of true for the Marked entry" the claim to be a
    /// tagged PDF — **and** a `/StructTreeRoot` exists. Both conditions, because §14.8.2.2.2's
    /// artifact by absence is a rule about what a tagged file left out of its tree, and a file that
    /// never claimed to follow §14.8 has left nothing out of anything: over the corpus that
    /// distinction is 831 599 characters, 98.6% of all the unreached content there is
    /// (`examples/unreached_content_census`, ADR 1100).
    ///
    /// `None` for every untagged document, which is where it costs one dictionary lookup.
    tagged: Option<crate::structure::Tree>,
    /// Which content stream the operators now being read came out of (§14.7.5.2).
    ///
    /// [`ContentStream::Page`] while the page's own `/Contents` is running, and replaced for the
    /// span of a form `XObject`'s or an appearance's stream by [`Interpreter::draw_xobject`] and
    /// [`Interpreter::draw_appearance`] — because a `/MCID` "uniquely identifies the
    /// marked-content sequence within its content stream" and not beyond it, so the two together
    /// are what names a sequence.
    ///
    /// **A Type 3 glyph description does not replace it, deliberately.** §9.6.4 makes a
    /// `/CharProc` how one *glyph* of the enclosing stream's text is painted; its marks belong to
    /// the show operation that asked for them, and therefore to whatever sequence encloses that.
    stream: ContentStream,
    /// One entry per open marked-content sequence that stated an `/MCID`, innermost last.
    ///
    /// What each entry accumulates is §14.8.3.3's content rectangle for that sequence — "derived
    /// from the shape of the enclosed content" — as [`Interpreter::draw`] unions in each command's
    /// own bound. `None` inside an entry is a sequence that has drawn nothing yet, which is a
    /// different fact from a sequence that drew something empty and is why the entry is an
    /// `Option` rather than a degenerate rectangle.
    ///
    /// **Empty for every untagged page**, which is 885 of the corpus's 974, so what those pay for
    /// this is one `std::vec::Vec::is_empty` per command.
    ///
    /// A stack rather than one accumulator because §14.7.5.1.1 forbids the nesting — "\[a]
    /// marked-content sequence corresponding to a structure content item shall not have another
    /// marked-content sequence for a structure content item nested within it" — and a file that
    /// does it anyway must not have the inner sequence's marks silently become the outer one's
    /// only extent. A stack costs one allocation on a tagged page and answers both.
    marking: Vec<marked::OpenSequence>,
    /// What each clip region of [`Self::list`] admits, indexed by its [`pdf_render::ClipId`].
    ///
    /// [`Interpreter::clip_extent`]'s memo, and empty for every page that never opens a
    /// marked-content sequence with an `/MCID` — the answers are only asked for while one is
    /// open.
    clip_extents: Vec<marked::ClipExtent>,
    /// §14.13.5's associated files, with the range of the readback their section covered.
    associated: Vec<(std::ops::Range<usize>, crate::attachment::Attachment)>,
    /// The images and forms drawn with their own `/Measure`; see
    /// [`Interpretation::measured_xobjects`].
    measured_xobjects: Vec<crate::measurement::MeasuredXObject>,
    /// How many §14.8.2.5.3 `ReversedChars` sections are open.
    ///
    /// A counter because marked content nests and the clause states no limit on it; a show
    /// string is reversed whenever at least one is open.
    reversed_chars: usize,
    /// Whether any annotation on this page sets §12.5.3's `NoZoom`.
    view_dependent: bool,
    /// Whether §8.7.3.1's lattice was laid against a magnification this caller stated.
    ///
    /// The second thing that makes a page's *marks* a function of the magnification, and the
    /// first that is content rather than an annotation: Table 74's `/TilingType` 1 and 3 space
    /// their cells "by a multiple of a device pixel", so a tiling placed under a stated
    /// magnification is placed differently at another one. See [`Interpreter::lattice`]
    /// and ADR 1080.
    ///
    /// **It is the content half, so it does more than `view_dependent` does.** ADR 0777's
    /// [`Replacement`] keeps the content and re-runs §12.5.3's annotation pass at the new
    /// magnification; a page whose *content* moved cannot be replaced that way, so this also
    /// withholds the checkpoint.
    magnified_tiling: bool,
    /// Where this run hands its list over in parts as it builds it, for a drawer that paints the
    /// page while it is read (ADR 1855) — claimed by the page's own run on the device's
    /// components ([`crate::progress::Parts::during`]), and `None` for every other run.
    hand_over: Option<crate::progress::Parts>,
    /// Where the last glyph of the page's ended, in the space the page's transform maps to,
    /// used to decide where a space belongs (ADR 5558).
    text_cursor: Option<(f32, f32)>,
    /// Where each shown code's readback sits on the page; see [`Interpretation::text_layer`].
    text_layer: Vec<Placed>,
    /// See [`Interpretation::glyph_marks`]: pushed under `Purpose::Print` alone.
    glyph_marks: Vec<pdf_render::GlyphMark>,
    /// Set under `Purpose::Print` alone by a glyph's fill (ADR 4981), another path's fill (ADR
    /// 5031) or a path's or a glyph's stroke (ADR 5045) just before it tiles, and taken by the
    /// first [`Interpreter::tile`] that runs, so that a tiling inside that cell records nothing.
    tiling_to_record: bool,
    /// What that tiling expanded, for the glyph's mark or the path's [`pdf_render::TiledFill`] to
    /// carry.
    recorded_tiling: Option<pdf_render::TilingMark>,
    /// The shape mask that tiling's stroke was applied as, where it was a stroke's (ADR 5045).
    recorded_shape: Option<SoftMaskId>,
    /// How many tiling cells are being interpreted: a path filled inside one records nothing,
    /// since the commands it would name are the cell's, which the tiling copies and folds after
    /// the record is taken (ADR 5031).
    tiling_cells_running: usize,
    /// The clip the innermost of those cells is run inside: the painted area's, and `None` where
    /// that has none. What it leaves of the one site a cell is run at is not what it leaves of the
    /// others ([`Interpreter::is_clipped_away`]).
    cell_region: Option<ClipId>,
    /// The steps of the tiling whose cell is about to be run, for [`Interpreter::run`] to take: what
    /// tells the cell from every stream begun inside it ([`Interpreter::circumstance`]).
    cell_begins: Option<(f32, f32)>,
    /// Table 74's `/BBox` of the tiling cell being interpreted and the transform that places it:
    /// what a `sh` with no bounds of its own paints on inside the cell
    /// ([`Interpreter::shading_surface`]). `None` outside a cell, and in one whose pattern states
    /// no usable box.
    cell_box: Option<([f32; 4], Transform)>,
    /// See [`Interpretation::image_marks`]: pushed under `Purpose::Print` alone.
    image_marks: Vec<pdf_render::ImageMark>,
    /// See [`Interpretation::tiled_fills`]: pushed under `Purpose::Print` alone.
    tiled_fills: Vec<pdf_render::TiledFill>,
    /// See [`Interpretation::unmarked_glyphs`]: counted under `Purpose::Print` alone.
    unmarked_glyphs: pdf_render::UnmarkedGlyphs,
    /// See [`Interpretation::colour_marks`]: pushed under `Purpose::Print` alone.
    colour_marks: Vec<pdf_render::ColourMark>,
    /// See [`Interpretation::colours_in_srgb`]: counted under `Purpose::Print` alone.
    colours_in_srgb: pdf_render::ColoursInSrgb,
    /// See [`Interpretation::annotations`]: pushed by the annotation pass alone,
    /// which runs after any `Checkpoint` is taken, so a checkpoint never holds one.
    annotation_marks: Vec<AnnotationMarks>,
    /// Whether an annotation's appearance is running under the print intent, so that
    /// `note_unpainted` has a span to add to: what the per-code test in `draw_code` reads first.
    recording_marks: bool,
    /// The annotation whose appearance is running now, for its reports: `Some` only inside
    /// `Interpreter::draw_annotation` and only for an annotation with an object number.
    annotation_drawing: Option<ObjectId>,
    /// How many separators [`Interpreter::separate_text`] inferred from position.
    inferred_separators: usize,
    /// The steps along a line the page has shown so far, and the provisional spaces they left,
    /// which [`Interpreter::settle_word_gaps`] decides when the page is finished (ADR 1515).
    word_gaps: text::WordGaps,
    /// The document's optional content configuration, if it has one (§8.11).
    ///
    /// Cloned from the viewer state rather than borrowed, because §12.6.4.13's action may
    /// have moved it and the interpreter reads it thousands of times per page.
    optional_content: Option<crate::optional_content::OptionalContent>,
    /// The viewer state, for the half of it the interpreter asks per annotation (§12.6.4.11).
    ///
    /// Owned only while §8.10.4's imported page is being drawn, and that is a correctness matter
    /// rather than a lifetime one: this state files §12.6.4.11's overrides and a person's own
    /// additions under [`ObjectId`], and two documents hand out the same object numbers — so the
    /// containing document's state, applied to a target document's annotations, would hide one
    /// annotation because an unrelated one was hidden. The imported page gets
    /// [`crate::view::ViewState::of`] its own document, carrying only the magnification, which is
    /// the reader's rather than either file's (§12.5.3).
    view: Cow<'a, crate::view::ViewState>,
    /// §12.7's widgets on this page whose appearance the host draws instead (§6.3.2.2).
    ///
    /// Empty for every caller that has not asked, which is every caller in this workspace but a
    /// native form host — see [`crate::view::WidgetAppearances`].
    delegated: BTreeSet<ObjectId>,
    /// How many enclosing `BDC /OC` sections are hidden.
    ///
    /// A counter rather than a flag because marked content nests, and the outermost hidden
    /// section wins: §8.11.2.1 says that if an outer level indicates content is to be
    /// hidden, "all inner levels shall be hidden regardless of their individual visibility
    /// states".
    hidden: usize,
    /// How many Type 3 glyph descriptions are being run, one per level of nesting.
    ///
    /// `d0` and `d1` are meaningful only inside one — §9.6.4 Table 111 says each "shall be
    /// used only in a content stream appearing in a Type 3 font's `CharProcs` dictionary"
    /// and this is what tells a stray one in a page's own content stream from a real one.
    glyph_depth: usize,
    /// How many soft-mask groups are being evaluated, one per level of nesting.
    ///
    /// See [`MAX_SOFT_MASK_DEPTH`]: a mask's group may set a mask of its own, and a
    /// document decides how deep that goes.
    soft_mask_depth: usize,
    /// How many nested content streams are being run, of any of §7.8.2's kinds.
    ///
    /// Zero while the page's own content runs; one inside a form, a glyph description, a
    /// tiling cell, a soft mask's group or an annotation's appearance invoked from it; and so
    /// on. [`Interpreter::run`] raises it on the way in, lowers it on the way out, and refuses
    /// the run at [`MAX_FORM_DEPTH`] — one counter for every kind, because the thing it
    /// bounds is one stack.
    nesting: usize,
    /// Which stream each of those [`Self::nesting`] runs is, outermost first, and the state it was
    /// begun in.
    ///
    /// A stream about to be run that is here already, begun alike, invokes itself without end and
    /// is refused there ([`closed_chain`], ADR 10506). One here already and begun otherwise may
    /// still end, and is run (ADR 0793); at the bound it is what makes the sentence a cycle's (ADR
    /// 1411).
    chain: Vec<closed_chain::Running>,
    /// Which Type 3 glyph descriptions are running, outermost first, by the stream object each is.
    ///
    /// ISO 32000-2 §9.6.4, as Errata Collection 3 amends it, makes a glyph description that
    /// "refers to itself directly or indirectly" implementation-dependent, so a description already
    /// here is refused at its re-entry rather than at [`MAX_FORM_DEPTH`] (ADR 1792). Empty at every
    /// seam a checkpoint is taken at, like [`Self::chain`], because no glyph is being drawn there.
    descriptions_running: Vec<ObjectId>,
    /// What reading the Type 3 glyph descriptions shown so far gave, for the shows to come
    /// (ADR 10186). Bounded by its own constant, and a function of the document's bytes, so a
    /// checkpoint need not take it back.
    glyph_readings: run::GlyphReadings,
    /// Whether the content being run is a figure whose colour is supplied from outside it.
    ///
    /// ISO 32000-2 §8.6.8 names two such circumstances and gives them one rule: "in any glyph
    /// description that uses the d1 operator (see 9.6.4, "Type 3 fonts") and to all other
    /// content streams invoked from within the same glyph description", and "in the content
    /// stream of an uncoloured tiling pattern (see 8.7.3.3, "Uncoloured tiling patterns") and
    /// to all other content streams invoked from within the uncoloured tiling pattern
    /// stream". In both, a listed set of operators "shall be ignored" — which is what makes
    /// the colour the figure is *used* with survive to the marks inside it.
    ///
    /// A flag rather than a counter, and saved and restored by whoever set it, because the
    /// clause extends the restriction to everything such a stream invokes: an inner figure
    /// finishing must not re-enable colour for the rest of an outer one.
    uncoloured: bool,
    /// Whether a `d1` glyph description is running, which is narrower than [`Self::uncoloured`]:
    ///
    /// ISO 32000-2 §9.6.4, Table 111, `d1`:
    ///
    /// > A glyph description that begins with the d1 operator should not execute any operators
    /// > that set the colour (or other colour-related parameters including transparency) in the
    /// > graphics state; any use of such operators shall be ignored and the glyph stream
    /// > continues to be processed without error (see 8.6.8, "Colour operators").
    ///
    /// So a `gs` there sets no transparency parameter, while §8.6.8's list for an uncoloured
    /// tiling pattern names no transparency entry. Saved and restored with `uncoloured`.
    shape_only_glyph: bool,
    /// §11.4.6's knockout group this content is a **direct element** of, and which of that
    /// clause's two initial backdrops it composites its elements with — `None` where this
    /// content is not a direct element of a knockout group at all.
    ///
    /// One field rather than a depth, for `uncoloured`'s reason, and a *kind* rather than a
    /// flag because the two answers part company at every site that has to state what an
    /// element composites onto: an element of an isolated knockout group composites onto
    /// transparency, so a construction that draws on transparency is exactly right for it,
    /// while an element of a non-isolated one composites onto the backdrop the group is
    /// painted over, which is the backdrop ADR 0327's construction retains and ADR 1256 hands
    /// each element a private clone of. ADR 1265.
    ///
    /// **A direct element and not a descendant**, which is §11.4.6's NOTE 6:
    ///
    /// > When a non-isolated group is nested within a knockout group, the initial backdrop of
    /// > the inner group is the same as that of the outer group; it is not the immediate
    /// > backdrop of the inner group.
    ///
    /// So this is set for a knockout group's own content and cleared by everything a
    /// non-knockout group or a soft mask opens: a group two levels down composites onto its
    /// parent's *accumulated* content, which is what "it is not the immediate backdrop"
    /// distinguishes. §11.4.4's NOTE 5 asks the same question from the other side, its first
    /// condition being that a group "has the same knockout attribute as its parent group" — a
    /// child flattened into a knockout parent would stop being *one* element of that parent
    /// and become several, which is precisely what §11.4.6 makes different.
    enclosing_knockout: Option<KnockoutKind>,
    /// Which reading of §11.6.4.3's `/AIS` the content being run painted its elements under.
    ///
    /// The entry decides whether a soft mask and the alpha constants are *shape* or
    /// *opacity*, and §11.4.6's weighted average is taken with the shape — so a knockout
    /// group's elements are built one way under each reading (`stated_shape`). Scoped to one
    /// scope's content — a group's, a cell's, a text object's, a combined fill and stroke's —
    /// because the entry is a graphics state parameter and `q`/`Q` bound it; and kept to one
    /// reading within a scope by sealing what was painted under the other
    /// (`transparency::Readings`, ADR 1319).
    readings: Readings,
    /// What the content being run is painting into, which decides what a colour becomes.
    compositing: Compositing,
    /// The blending colour space in force here, named where this tree does not composite in it.
    ///
    /// §11.3.4 makes the space part of the model rather than a property of the output — "\[t]he
    /// result of the computation thus depends on the colour space in which the colours are
    /// represented" — and two clauses decide which one is in force at any point. §11.4.7 roots
    /// it at the page group and §11.6.6 inherits it down the group stack, taking a group's own
    /// `/CS` only where that group is isolated. `None` is a space whose components are the
    /// three the device raster already holds, which is what this tree composites in; `Some`
    /// names one that is not, and is what gets reported where it is introduced — unless it
    /// is drawn: a four-component space by [`Interpreter::group_press`]'s pair, and
    /// `DeviceGray` under [`Compositing::Grey`] since ADR 0790.
    blending: Option<transparency::Departure>,
    /// Whether the space in force changed anywhere below the page group, on the page itself.
    ///
    /// §11.4.7's page group is drawn in its own space by running the page twice, once per plane
    /// of its four components (`crate::colour::Plane`), and that answers the *page*: a group
    /// inside it that introduces a different space would need its own pair of rasters and a
    /// conversion between the two spaces at its `Do`. Where one does, the page is drawn on the
    /// device's components and reported instead — narrowing the page's own condition until it
    /// stopped firing is the failure this flag exists to avoid.
    ///
    /// **"On the page itself" is the whole of the condition.**
    /// A *soft mask's* group is not painted onto the page: §11.5.3 composites it against its own
    /// backdrop and takes one luminosity from the result, which becomes an alpha. So a space
    /// declared inside one says nothing about the space the page composites in, and
    /// [`Interpreter::build_soft_mask`] scopes this flag the way it already scoped
    /// [`Interpreter::blending`]. ADR 0276.
    blending_changed: bool,
    /// Whether §11.7.5.2's opacity conditions held wherever the content being run was invoked.
    ///
    /// The clause's fifth and sixth conditions are about *ancestry* rather than about the mark:
    ///
    /// > The foregoing four conditions were also true at the time the `Do` operator was invoked
    /// > for the group containing the object, as well as for any direct ancestor groups.
    ///
    /// > If the current colour is a tiling pattern, all objects in the definition of its pattern
    /// > cell also satisfy the foregoing conditions.
    ///
    /// A mark inside a transparency group cannot see either from its own graphics state, because
    /// §11.6.6 resets the blend mode, both alpha constants and the soft mask before the group's
    /// content runs — and a tiling pattern's cell starts with them reset for §11.6.7's reason
    /// (`Interpreter::cell_state`). So the answer is carried down instead: one flag rather than a
    /// stack, for [`Self::enclosing_knockout`]'s reason, since what it guards is a property every
    /// enclosing scope shares. Saved and restored by whoever narrows it.
    opaque_ancestry: bool,
    /// §11.7.5.2's channel: every elementary mark the page paints, with the function in force
    /// when it was painted, so that a backend can apply the clause's choice per pixel after all
    /// compositing rather than per colour before it.
    ///
    /// Inert until a mark carries a function, which is what keeps the pages that state none —
    /// all but one of the corpus (`examples/transfer_function_census`) — paying nothing for it.
    /// `finished` puts it on the list; see [`pdf_render::TransferBuilder`] and ADR 1125.
    transfers: pdf_render::TransferBuilder,
    /// One [`pdf_render::TransferMap`] per distinct [`Transfer`] this page has stated.
    ///
    /// Building a map evaluates the file's functions at every one of 768 eight-bit inputs, and a
    /// page states a handful of transfers against thousands of marks, so the answer is memoised
    /// against the `Arc` the graphics state holds rather than rebuilt per mark.
    transfer_maps: Vec<(Arc<Transfer>, Arc<pdf_render::TransferMap>)>,
    /// The components of §10.8.3's simulated press the latest non-stroking (`[0]`) and stroking
    /// (`[1]`) overprint decision found its mark opaque for, read by [`Interpreter::draw_mark`] for
    /// a mark that carries §11.7.4.3's special mode; `None` where no press made that decision. Two,
    /// because §8.6.7 gives each kind of operation its own parameter and a `B` decides both before
    /// it paints either. Written by every route that answers with
    /// [`pdf_render::BlendMode::Overprint`] and nowhere else, so neither is older than the mark it
    /// is read for (ADR 3806).
    overprint_opaque_for: [Option<Arc<pdf_render::OpaqueFor>>; 2],
    /// Whether a tiling pattern's cell is being interpreted.
    ///
    /// §8.7.3.1's cell is interpreted **once** and its commands copied to every site
    /// (`Interpreter::repeat_cell`, ADR 0430), so a mark drawn inside one stands for as many
    /// marks as the tiling has sites and §11.7.5.2's channel cannot carry it: one shape would
    /// occlude one tile. It does not have to: the clause's sixth condition makes the *object
    /// painted with the pattern* the elementary object it chooses a function for, so the
    /// function is the one in force at that mark and [`Interpreter::record_tiling`] puts it on
    /// the finished tiling. A cell's own marks therefore carry none (ADR 1266).
    tiling_cell: bool,
    /// Whether every object of the cell being interpreted is §11.7.5.2's *fully opaque*.
    ///
    /// > If the current colour is a tiling pattern, all objects in the definition of its
    /// > pattern cell also satisfy the foregoing conditions.
    ///
    /// The clause's sixth condition, accumulated over the cell's marks by
    /// [`Interpreter::transfer_for_mark`] because that is where the other five are already
    /// read. Scoped by [`Interpreter::tile`] beside [`Self::tiling_cell`].
    tiling_cell_opaque: bool,
    /// Whether a group changed the blending space in force, with something compositing in
    /// it, while colours were being resolved for a space that is not the device's.
    ///
    /// The record a *group-scoped* pair run reads where the page-scoped construction reads
    /// [`Interpreter::blending_changed`]: §11.6.6's departure reports fire only where the
    /// device's components are what is composited on, so a departure met during a pair's
    /// subtractive runs would otherwise be drawn approximately in silence. The pair run
    /// that finds this set discards its pair and re-runs on the device, where the same
    /// group reports ordinarily. Scoped by [`Interpreter::group_commands`] around a pair
    /// attempt and left alone everywhere else, so that a departure inside a nested
    /// ordinary group still reaches the pair enclosing it; a soft mask's run restores it
    /// exactly, since a space inside a mask is the mask's own (ADR 0276).
    nested_space_departed: bool,
    /// The spot colourants a mark painted on this run that §10.8.3's simulated device has no
    /// plane for, the page having named more than `colourants::MAX_SPOT_PLANES` carry.
    ///
    /// Filled per painting operator by [`Interpreter::note_colourants_without_a_plane`], and only
    /// on a run carrying spot planes; what the page's [`crate::colourants::Separation`] names.
    /// ADR 1311.
    without_a_plane: BTreeSet<pdf_syntax::Name>,
    /// The spot colourants §10.8.3's simulated device carries on this run, whatever the content
    /// being run composites in.
    ///
    /// §11.7.3's first bullet, which this tree takes: "the spot colour passes directly through
    /// the group hierarchy to the device, with no colour conversions performed". So the device's
    /// spot colourants are the run's rather than the group's — a subtractive group carries them
    /// in its [`Compositing::Subtractive`], and a group compositing in one or three components
    /// carries them here, where every colour it resolves reads them
    /// (`Compositing::paint_beside`). Empty inside a soft mask's group, where "spot colours shall
    /// not be available", and on every run a backend draws unseparated. ADRs 1311, 1329.
    spots_beside: crate::colour::DeviceSpots,
    /// The conversion out of a group's own space composed with the conversion into its
    /// parent's, per pair of spaces and rendering, sampled once per interpretation.
    ///
    /// A memo of a pure function of its key, kept because a page draws one shape of group many
    /// times and the sampling is thousands of conversions. See
    /// `Interpreter::conversion_into_parent`.
    into_parent:
        BTreeMap<(Compositing, Compositing, Rendering, Option<usize>), transparency::ComposedOut>,
    /// Whether §11.4.6's mode at the `Do` may rest on one solid colour, and how often it has.
    ///
    /// A press pair's two runs each compare only their own plane's components, so a pair whose
    /// runs parted over that comparison is run again with it refused
    /// (`Interpreter::black_half`, ADR 1657).
    one_colour: transparency::OneColour,
    /// The named-resource lookups this interpretation makes, where a caller asked to be told.
    ///
    /// `None` for every caller but [`interpret_ledgered`], and then the cost is one test per
    /// lookup. Borrowed rather than owned so that §11.4.7's two runs of one page write one
    /// ledger between them, and so that `for_page` produces the same interpreter from the same
    /// inputs whether or not anybody is keeping the ledger. [`ledger`] says what it is for.
    ledger: Option<&'a std::cell::RefCell<Ledger>>,
    /// Why the four components §11.4.7 names cannot be sampled into a press, if they cannot.
    ///
    /// [`PagePress::Beyond`]'s reason, carried into the report. A press a *document* names is drawn
    /// rather than reported (ADR 0272), so what is left here is a four-component space that is not
    /// an ICC profile, and a page whose presses have spent the memory it may keep.
    blending_beyond: Option<transparency::BeyondPress>,
    /// The distinct presses this interpretation has named, and the budget it spends on them.
    ///
    /// Shared by every run of the page — §11.4.7's pair is one content stream interpreted
    /// twice — so that a press is sampled once and counted once. ADR 0417.
    presses: &'a crate::colour::Presses,
    /// §8.10.4's target documents a host supplied, empty for every caller that supplied none.
    references: &'a Supply,
    /// The clip §12.5.3's annotation pass draws every appearance inside, or `None` for a page of
    /// the document this interpretation opened.
    ///
    /// `None` is the ordinary answer and the clause's: an annotation is drawn *over* the page and
    /// is not bounded by anything the content stream clipped. §8.10.4's imported page is the one
    /// exception, and it is the standard's — §8.10.4.1 clips the whole imported page "to the
    /// boundaries of its bounding box", and §8.10.4.3 makes that page's annotation appearances
    /// part of its rendering, so they are inside the proxy's box like everything else it brought.
    annotations_clipped_to: Option<ClipId>,
}

/// What `d`'s operands said beside the pattern [`set_dash`] set from them, for the caller to report.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct DashFaults {
    /// An element or the phase was not a number, so no pattern was set (ADR 3335).
    not_numbers: bool,
    /// Operands stood outside the array and its phase, and were not read (ADR 3354).
    left_over: bool,
}

/// Applies the `d` dash operator, saying what its operands held that states no pattern.
///
/// The whole dash array and phase are read, as §8.4.3.6 states them (ADR 0018), by
/// [`read_dash`], the reading `/D` shares. The array is [`run::FlatArray`]'s last bracketed run,
/// the reading `TJ` shares, and the phase is the operand nearest `d` after it, as §7.8.2 has
/// an operator's operands "immediately precede" it.
fn set_dash(operands: &[Object], stroke: &mut Stroke) -> DashFaults {
    let Some(run::FlatArray {
        before,
        elements,
        after,
    }) = run::FlatArray::last_of(operands)
    else {
        // No array at all: nothing states a pattern, and whatever stands there was left over.
        return DashFaults {
            not_numbers: false,
            left_over: !operands.is_empty(),
        };
    };
    let (phase, after_rest) = match after.split_last() {
        None => (DashPhase::Absent, after),
        Some((operand, rest)) => (DashPhase::of(operand.as_number()), rest),
    };
    let left_over = !before.is_empty() || !after_rest.is_empty();
    let Some((array, phase)) = read_dash(elements.iter().map(Object::as_number), phase) else {
        return DashFaults {
            not_numbers: true,
            left_over,
        };
    };
    apply_dash(array, phase, stroke);
    DashFaults {
        not_numbers: false,
        left_over,
    }
}

/// A dash array's elements and its phase as numbers, ISO 32000-2 §8.4.3.6, or `None` where one of
/// them is not a number.
///
/// > The dash array's elements shall be numbers that specify the lengths of alternating dashes
/// > and gaps; the numbers shall be nonnegative and not all zero. The dash phase shall be a number
/// > that specifies the distance into the dash pattern at which to start the dash.
///
/// Shared by `d` and Table 57's `/D`, so that the two routes §8.4.1's NOTE 1 allows read one
/// pattern. An element that is not a number makes the array no dash array at all: dropping it
/// would read `[3 (x) 1]` as `[3 1]`, a pattern the file never stated in which the `1` that was a
/// dash has become a gap. §8.4.1 has a parameter "of the correct type", and a value of the wrong
/// type is not one that clipping into a range could repair, so the caller sets nothing, leaves the
/// pattern in force and reports the operand — the answer `Unsupported::ColourOperands` gives a
/// colour operator whose operands state no colour (ADR 3335). A phase that is absent reads as
/// zero, the value `[] 0 d` states.
fn read_dash(
    elements: impl IntoIterator<Item = Option<f64>>,
    phase: DashPhase,
) -> Option<(Vec<f32>, f32)> {
    let array = elements
        .into_iter()
        .map(|element| element.and_then(finite))
        .collect::<Option<Vec<f32>>>()?;
    let phase = match phase {
        DashPhase::Absent => 0.0,
        DashPhase::Number(phase) => finite(phase)?,
        DashPhase::NotANumber => return None,
    };
    Some((array, phase))
}

/// A dash pattern's phase operand as [`read_dash`] meets it: absent, a number, or something else.
#[derive(Debug, Clone, Copy)]
enum DashPhase {
    /// No phase follows the array.
    Absent,
    /// The phase, as a number.
    Number(f64),
    /// An object that is not a number where the phase stands.
    NotANumber,
}

impl DashPhase {
    /// The phase an operand that is present states: a number, or not one.
    fn of(number: Option<f64>) -> Self {
        number.map_or(Self::NotANumber, Self::Number)
    }
}

/// Table 53's line cap style, ISO 32000-2 §8.4.3.3.
///
/// One function rather than a `match` beside each of the two operators that set it — `J` and
/// Table 57's `/LC` — because §8.4.1's NOTE 1 says a parameter "can be specified either way"
/// and the two ways have to mean the same thing. Three corpus documents set the cap through
/// `/LC` and it reached nothing at all until §8.4.3 was read as a family.
///
/// The clause defines the codes 0, 1 and 2, and §8.4.1 says what a processor does with a numeric
/// parameter outside its range:
///
/// > Parameters that are numeric values, such as the current colour, line width, and miter
/// > limit, shall be clipped into valid range, if necessary.
///
/// The cap is a number, so a code below 0 is clipped to 0 and one above 2 to 2: `3 J` is the
/// projecting square cap. The sentence names no initial value, and the clipped code is the one a
/// range gives (ADR 3336).
fn line_cap(code: i64) -> LineCap {
    // not a repair: §8.4.1's clipping into the valid range, quoted above.
    match code.clamp(0, 2) {
        0 => LineCap::Butt,
        1 => LineCap::Round,
        _ => LineCap::Square,
    }
}

/// Table 54's line join style, ISO 32000-2 §8.4.3.4. Set by `j` and by Table 57's `/LJ`, and
/// clipped into the codes 0 to 2 by §8.4.1's sentence, as [`line_cap`] is.
fn line_join(code: i64) -> LineJoin {
    // not a repair: §8.4.1's clipping into the valid range, as in `line_cap`.
    match code.clamp(0, 2) {
        0 => LineJoin::Miter,
        1 => LineJoin::Round,
        _ => LineJoin::Bevel,
    }
}

/// The miter limit, ISO 32000-2 §8.4.3.5. Set by `M` and by Table 57's `/ML`.
///
/// Clamped below at 1, which §8.4.1 asks for — "\[p]arameters that are numeric values, such
/// as the current colour, line width, and miter limit, shall be clipped into valid range".
/// The valid range starts at 1 because the ratio the limit bounds is a miter length over a
/// line width, and §8.4.3.5's formula makes that ratio `1 / sin(φ/2)`, which is never below
/// one. A smaller limit would convert every join to a bevel, including a straight one.
fn miter_limit(limit: f32) -> f32 {
    limit.max(1.0)
}

/// Puts a dash array and phase into the graphics state, ISO 32000-2 §8.4.3.6.
///
/// Shared by the `d` operator and an `/ExtGState`'s `/D` entry, which Table 57 defines as
/// the same pattern written as a real array. The two arrive in different shapes and mean the
/// same thing, and this is the one place that decides what a pattern means.
fn apply_dash(array: Vec<f32>, phase: f32, stroke: &mut Stroke) {
    // §8.4.3.6: "If the dash array is empty, the dash phase shall be zero and the path shall
    // be stroked with a solid, unbroken line."
    let total: f32 = array.iter().sum();
    // The same clause requires the elements to be "nonnegative and not all zero". A file
    // breaking that describes no pattern at all, so it is drawn solid — the one rendering
    // both remaining readings agree on — rather than left as whatever the previous `d` set.
    if array.is_empty() || total <= 0.0 || array.iter().any(|length| *length < 0.0) {
        stroke.dash_array.clear();
        stroke.dash_phase = 0.0;
        return;
    }

    // An odd-length array alternates on and off across its own end: `[3]` is three on, three
    // off. Repeating it once states the same pattern with an even length, which is what a
    // rasteriser's dash primitive takes, and does it here so that both backends receive one
    // meaning rather than each deriving it.
    stroke.dash_array = if array.len().is_multiple_of(2) {
        array
    } else {
        array.repeat(2)
    };
    // §8.4.3.6: "If the dash phase is negative, it shall be incremented by twice the sum of
    // all lengths in the dash array until it is positive." The pattern repeats with that
    // period, so one remainder is every increment the sentence asks for.
    stroke.dash_phase = if phase < 0.0 {
        phase.rem_euclid(total * 2.0)
    } else {
        phase
    };
}

#[cfg(test)]
mod tests {
    use pdf_render::Point;

    use super::{FontCache, base_transform, displayed_size, interpret_with, interpret_with_fonts};
    use crate::page::Page;

    /// Corpus documents with more than one page, and one that §11.4.7 interprets twice.
    ///
    /// The first four each draw twenty-odd fonts across their pages and reuse nearly all of
    /// them, which is what makes the equality below worth asserting; `bug1755507.pdf` sets a
    /// `DeviceCMYK` blending space, so `interpret_with` runs the subtractive pair over one page
    /// and the two halves share one cache — the *other* population a kept font reaches.
    const REUSING_PAGES: [&str; 5] = [
        "tracemonkey_annotation_on_page_8.pdf",
        "comments.pdf",
        "issue12337.pdf",
        "issue19239.pdf",
        "bug1755507.pdf",
    ];

    /// The whole of an interpretation, as a string two arms can be compared by.
    ///
    /// The `Debug` rendering rather than [`pdf_render::DisplayList::geometry_digest`], which
    /// hashes the *geometry* and would pass a difference in a paint — and a font decides a
    /// glyph's outline, so a wrong font is exactly a difference this must not miss.
    /// `examples/display_list_digest` compares two revisions the same way.
    fn everything(interpretation: &super::Interpretation) -> String {
        format!(
            "{:?}|{:?}|{}|{}|{}",
            interpretation.display_list,
            interpretation.unsupported,
            interpretation.text,
            interpretation.glyphs,
            interpretation.view_dependent,
        )
    }

    /// ADR 0710. A font kept from an earlier page must change what the next page *costs* and
    /// nothing about what it says — the property `CLAUDE.md` rests the oracle's comparison on.
    ///
    /// **Each assertion was calibrated against the defect it is about** (trap 13), and what that
    /// found is the reason there are three rather than one:
    ///
    /// - Against a `FontCache::get` that answers with *any* held font instead of the keyed one,
    ///   the comparison fails on page 2 of the first document. So the equality catches a key
    ///   confusion **inside** a document, which is what it is for.
    /// - Against a `Kept::bind` stubbed never to rebind, it **passes**, and only the
    ///   `rebound` assertion fails. Four documents' font dictionaries simply do not land on the
    ///   same object numbers, so a cache that answered across files would not be caught by
    ///   comparing pictures — which is exactly why the binding is asserted directly rather than
    ///   trusted to show up as a wrong glyph.
    /// - Without `hits > 0` the whole comparison could pass with the cache never consulted.
    #[test]
    fn a_kept_font_changes_what_a_page_costs_and_not_what_it_says() {
        let corpus =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
        let shared = FontCache::new();
        let mut compared = 0_usize;
        for name in REUSING_PAGES {
            let Ok(bytes) = std::fs::read(corpus.join(name)) else {
                continue;
            };
            let Ok(document) = pdf_syntax::Document::open(bytes) else {
                continue;
            };
            let state = crate::view::ViewState::of(&document);
            let pages = crate::Pages::new(&document);
            for index in 0..pages.len().min(5) {
                let Some(page) = pages.get(index) else { break };
                // Alone first: a fresh cache per call is what every other caller in this
                // workspace does, and it is the answer the kept one has to reproduce.
                let alone = everything(&interpret_with(&document, &page, &state));
                let kept = everything(&interpret_with_fonts(&document, &page, &state, &shared));
                assert_eq!(
                    alone,
                    kept,
                    "{name} page {} differs when a font is kept",
                    index + 1
                );
                compared = compared.saturating_add(1);
            }
        }
        assert!(compared > 0, "no multi-page corpus document was readable");
        let report = shared.report();
        assert!(
            report.hits > 0,
            "the cache answered nothing, so the comparison above tested nothing: {report:?}"
        );
        assert!(
            report.rebound > 0,
            "one cache walked several documents without rebinding once: {report:?}"
        );
        assert!(
            report.bytes <= report.budget,
            "the budget was exceeded: {report:?}"
        );
    }

    /// A budget smaller than one font holds nothing, and answers exactly as an empty cache does.
    ///
    /// The eviction path, which no document this project owns reaches at [`super::FONT_BUDGET`]
    /// — `examples/font_cache_budget` is where that is measured — and which is therefore
    /// otherwise unexercised. `pdf_syntax::DecodedStreams::with_budget` exists for this reason
    /// and this test is the same shape.
    #[test]
    fn a_budget_too_small_for_one_font_keeps_none_and_changes_no_answer() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/tracemonkey_annotation_on_page_8.pdf");
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let Ok(document) = pdf_syntax::Document::open(bytes) else {
            return;
        };
        let state = crate::view::ViewState::of(&document);
        let pages = crate::Pages::new(&document);
        let starved = FontCache::with_budget(64);
        for index in 0..pages.len().min(3) {
            let Some(page) = pages.get(index) else { break };
            let alone = everything(&interpret_with(&document, &page, &state));
            let kept = everything(&interpret_with_fonts(&document, &page, &state, &starved));
            assert_eq!(
                alone,
                kept,
                "page {} differs under a starved cache",
                index + 1
            );
        }
        let report = starved.report();
        assert_eq!(report.fonts, 0, "a 64-byte budget kept a font: {report:?}");
        assert_eq!(
            report.hits, 0,
            "a 64-byte budget answered a lookup: {report:?}"
        );
    }

    /// A page 400 wide and 200 tall, with no crop offset, at `rotate` degrees.
    fn landscape(rotate: u16) -> Page {
        Page {
            id: None,
            appended: None,
            dict: pdf_syntax::Dictionary::default(),
            resources: std::sync::Arc::default(),
            media_box: [0.0, 0.0, 400.0, 200.0],
            substituted_media_box: None,
            damaged_dictionary: None,
            crop_box: [0.0, 0.0, 400.0, 200.0],
            crop_box_defined: false,
            bleed_box: [0.0, 0.0, 400.0, 200.0],
            trim_box: [0.0, 0.0, 400.0, 200.0],
            art_box: [0.0, 0.0, 400.0, 200.0],
            display_box: [0.0, 0.0, 400.0, 200.0],
            clip_box: [0.0, 0.0, 400.0, 200.0],
            print_box: [0.0, 0.0, 400.0, 200.0],
            print_clip_box: [0.0, 0.0, 400.0, 200.0],
            rotate,
            user_unit: 1.0,
        }
    }

    /// ISO 32000-2 §7.7.3.3 Table 31: `/Rotate` is "the number of degrees by which the page
    /// shall be rotated **clockwise** when displayed".
    ///
    /// Clockwise *as displayed*, and this space is y-up, so the check is written in terms of
    /// where a corner ends up rather than in terms of a matrix — a matrix can be transcribed
    /// wrongly and still look like the right kind of thing.
    ///
    /// The user-space point checked is the page's **top-left** corner, `(0, H)`. Turn a sheet
    /// of paper 90° clockwise and its top-left corner becomes the *top-right* one, which in
    /// this y-up space with the rotated page `H` wide and `W` tall is `(H, W)`. Turn it 270°
    /// clockwise and the same corner becomes the bottom-left, `(0, 0)`.
    ///
    /// This test was confirmed to fail with the 90 and 270 matrices exchanged.
    #[test]
    fn rotation_turns_the_page_clockwise_as_displayed() {
        let (width, height) = (400.0_f32, 200.0_f32);
        let top_left = Point::new(0.0, height);

        let unrotated = base_transform(&landscape(0)).apply(top_left);
        assert_eq!((unrotated.x, unrotated.y), (0.0, height), "0 degrees");

        // Clockwise: the top-left corner becomes the top-right of a page that is now
        // `height` wide and `width` tall.
        let quarter = base_transform(&landscape(90)).apply(top_left);
        assert_eq!((quarter.x, quarter.y), (height, width), "90 degrees");

        let half = base_transform(&landscape(180)).apply(top_left);
        assert_eq!((half.x, half.y), (width, 0.0), "180 degrees");

        // Three quarters clockwise puts it at the origin.
        let three_quarters = base_transform(&landscape(270)).apply(top_left);
        assert_eq!(
            (three_quarters.x, three_quarters.y),
            (0.0, 0.0),
            "270 degrees"
        );
    }

    /// Every corner of the page must land inside the rotated page, at every angle.
    ///
    /// The corner test above pins the direction; this pins that the translation which brings
    /// a rotation back into the positive quadrant is the right one. A sign error in either
    /// would otherwise put content off the page, where a comparison sees a blank sheet and
    /// reports a difference without saying it was a placement.
    #[test]
    fn every_corner_lands_inside_the_rotated_page() {
        for rotate in [0, 90, 180, 270] {
            let page = landscape(rotate);
            let size = displayed_size(&page);
            let transform = base_transform(&page);
            for corner in [
                Point::new(0.0, 0.0),
                Point::new(400.0, 0.0),
                Point::new(0.0, 200.0),
                Point::new(400.0, 200.0),
            ] {
                let mapped = transform.apply(corner);
                assert!(
                    (0.0..=size.width).contains(&mapped.x)
                        && (0.0..=size.height).contains(&mapped.y),
                    "rotate {rotate}: {corner:?} landed at {mapped:?}, outside {size:?}"
                );
            }
        }
    }
}
