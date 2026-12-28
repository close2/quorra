//! `gs` and Table 57: the graphics state parameter dictionary, entry by entry.
//!
//! §10.5's transfer function lives here too, because Table 57's `/TR`, `/TR2` and `/HT` are the
//! three ways a file states one — the clause's own two bullets, the second of which reaches into a
//! halftone dictionary and is why this module reads §10.6.5 for one entry and nothing else.

use std::sync::Arc;

use pdf_render::BlendMode;
use pdf_syntax::{Dictionary, Document, Object, RepairClass};

use super::colour::{BlackPoint, Intent};
use super::report::{DASH_NOT_NUMBERS, Unsupported};
use super::run::name_at;
use super::{
    DashPhase, GraphicsState, Interpreter, apply_dash, line_cap, line_join, miter_limit, read_dash,
};
use crate::black_generation::BlackGeneration;
use crate::narrowing::finite;
use crate::resource_walk::ResourceWalk;

pub(crate) use crate::transfer::{Stated, Transfer};

/// What a halftone dictionary said about **one** component's transfer function.
///
/// Three answers for the same reason [`Stated`] has three, one component down: §10.6.5's tables
/// make `TransferFunction` optional and let its value be the name `Identity`, and those are
/// different instructions. A halftone that says nothing leaves the graphics state's `/TR` in force
/// for that component; one that names `Identity` **overrides it with the identity function**, which
/// turns it off. Folding the two together would let a `/TR` survive an `/HT` written to stop it.
#[derive(Debug, Clone, Default)]
enum Component {
    /// The halftone dictionary has no `TransferFunction` for this component.
    #[default]
    Unsaid,
    /// It names `Identity`: "\[t]he name Identity may be used to specify the identity function."
    Identity,
    /// It carries a function.
    Function(Arc<crate::function::Function>),
}

/// ISO 32000-2 §10.5's transfer function: its two sources, and what the device is handed.
///
/// The clause states two, and states which wins:
///
/// > - The current transfer function parameter in the graphics state shall consist of either a
/// >   single transfer function or an array of four separate transfer functions …
/// > - The current halftone parameter in the graphics state may specify transfer functions as
/// >   optional entries in halftone dictionaries (see 10.6.5, "Halftone dictionaries"). … A
/// >   transfer function specified in a halftone dictionary shall override the corresponding one
/// >   specified by the current transfer function parameter in the graphics state.
///
/// **Why a screen owes the second bullet, when §10.6 is `inapplicable` here.** A halftone
/// dictionary holds two unrelated things: a *screen* — a frequency, an angle, a spot function, a
/// threshold array — and a `TransferFunction`. §10.1's list of rendering steps makes only the first
/// conditional on the device: "\[i]f the raster output device supports PDF-defined halftoning, apply
/// halftoning according to 10.6", against an unconditional "\[f]or any object for which transfer
/// functions are in effect, apply those transfer functions". §10.6.1 then says outright what a
/// device needing no screen still owes: "\[h]alftoning is not required for such devices; **after
/// gamma correction by the transfer functions**, the colour components shall be transmitted
/// directly to the device." So the screen is inapplicable and the entry beside it is not — the
/// dictionary is the *carrier*, and this module reads that one entry out of it and nothing else.
///
/// **Both are graphics state parameters** (Table 52's `halftone` and `transfer`), so both are saved
/// and restored by `q`/`Q`, and either can be set without the other. They are therefore kept apart
/// and composed, rather than folded at the `gs`: a later `/TR /Identity` must clear the first
/// bullet without touching the second, and a later `/HT /Default` the reverse.
#[derive(Debug, Clone, Default)]
pub(super) struct TransferState {
    /// Table 57's `/TR` or `/TR2`.
    stated: Option<Arc<Transfer>>,
    /// The current halftone's `TransferFunction`, per component of each device.
    halftone: HalftoneTransfer,
    /// The two composed, which is what every mark on the page is coloured through.
    ///
    /// Derived, never assigned: [`TransferState::compose`] is the only writer, and it runs
    /// whenever either source moves. Kept rather than computed at each mark because a page has one
    /// `gs` per state and many marks under it.
    effective: Option<Arc<Transfer>>,
    /// The same, as a `DeviceGray` colour takes it on §10.8.3's simulated press: the black
    /// function alone ([`Transfer::grey_alone`]). Derived beside `effective` so that every grey
    /// mark under one state shares one `Arc`, which is what the interpreter's map cache is keyed by.
    grey_alone: Option<Arc<Transfer>>,
}

impl TransferState {
    /// Whether the two are one selection, or none: a function has no equality to ask, so one stated
    /// by two `gs` operators is two.
    pub(super) fn is_that_of(&self, other: &Self) -> bool {
        match (&self.effective, &other.effective) {
            (None, None) => true,
            (Some(one), Some(two)) => Arc::ptr_eq(one, two),
            _ => false,
        }
    }

    /// What the file has stated, for the one caller entitled to ask.
    ///
    /// **That caller is [`super::Interpreter::transfer_for_mark`] and no other**, because what a
    /// mark is painted with is §11.7.5.2's choice between this and the page's default rather than
    /// this on its own. There used to be a second accessor here — `in_force`, handing out a
    /// `&Transfer` for a caller that applied it immediately — and every one of its callers was a
    /// place making that choice by omission.
    pub(super) fn shared(&self) -> Option<&Arc<Transfer>> {
        self.effective.as_ref()
    }

    /// [`TransferState::shared`]'s counterpart for a mark whose colour is `DeviceGray`, asked by
    /// the same caller once it has chosen the function.
    pub(super) fn shared_grey_alone(&self) -> Option<&Arc<Transfer>> {
        self.grey_alone.as_ref()
    }

    /// Composes the two sources, the halftone's overriding "the corresponding one" per component.
    ///
    /// A state in which no component is mapped is `None` rather than three identities, which keeps
    /// every "is a transfer function in force" question — the shading cache's, §11.7.5.2's report's
    /// — asking what it means to ask.
    fn compose(&mut self) {
        let stated = self.stated.as_deref();
        let pick =
            |halftone: &Component, stated: Option<Arc<crate::function::Function>>| match halftone {
                Component::Unsaid => stated,
                Component::Identity => None,
                Component::Function(function) => Some(Arc::clone(function)),
            };
        let additive = std::array::from_fn(|index| {
            pick(
                &self.halftone.additive[index],
                stated.and_then(|stated| stated.additive_channel(index)),
            )
        });
        let process = pdf_colour::transfer::Process::ALL.map(|colourant| {
            pick(
                &self.halftone.process[colourant.index()],
                stated.and_then(|stated| stated.process_channel(colourant)),
            )
        });
        let nonprimary = pick(
            &self.halftone.nonprimary,
            stated.and_then(Transfer::nonprimary_channel),
        );
        let named = self
            .halftone
            .named
            .iter()
            .map(|(name, component)| {
                (
                    Arc::clone(name),
                    pick(component, stated.and_then(Transfer::nonprimary_channel)),
                )
            })
            .collect();
        let effective = Transfer::from_components(additive, process, nonprimary, named);
        self.grey_alone = effective
            .maps_anything()
            .then(|| Arc::new(effective.grey_alone()));
        self.effective = effective.maps_anything().then(|| Arc::new(effective));
    }
}

/// A halftone dictionary's `TransferFunction`s, per component of each device this tree draws on.
///
/// §10.6.5.6 names a Type 5 halftone's components by the device's colourants, "Red , Green , and
/// Blue for `DeviceRGB` ; Cyan , Magenta , Yellow , and Black for `DeviceCMYK`", so the screen and
/// §10.8.3's simulated press read different keys of one dictionary (ADR 3769).
#[derive(Debug, Clone, Default)]
struct HalftoneTransfer {
    /// The screen's red, green and blue.
    additive: [Component; 3],
    /// The simulated press's cyan, magenta, yellow and black.
    process: [Component; 4],
    /// The simulated press's spot colourants that have no entry of their own.
    nonprimary: Component,
    /// A Type 5 halftone's entries by any other colourant name, which on the simulated press are
    /// its spot colourants of those names (ADR 3808).
    named: Vec<(Arc<[u8]>, Component)>,
}

impl HalftoneTransfer {
    /// One answer for every component of both devices.
    fn every(component: &Component) -> Self {
        Self {
            additive: std::array::from_fn(|_| component.clone()),
            process: std::array::from_fn(|_| component.clone()),
            nonprimary: component.clone(),
            named: Vec::new(),
        }
    }
}

/// Table 57's `/HT`, read for §10.5's second bullet and for nothing else.
///
/// `None` where the entry says nothing this reader can act on, which leaves the halftone in force.
///
/// The entry is "dictionary, stream, or name", and the three shapes are three different answers:
///
/// - **the name `/Default`**, which Table 57 defines as "the halftone that was in effect at the
///   start of the page". Table 52 says what that is — "a PDF reader shall initialise this to a
///   suitable device dependent value" — so it is *this device's* halftone, and a device halftone is
///   not a halftone dictionary in the file and specifies no `TransferFunction`. `/HT /Default`
///   therefore takes an earlier `/HT`'s override off and reveals whatever `/TR` states, which is
///   [`Component::Unsaid`] in every component rather than `None` here.
/// - **a Type 5 dictionary**, whose keys are colourant names: each component takes its own entry's
///   `TransferFunction`, and a component with no entry of its own takes `/Default`'s, which Table
///   132 requires. §10.6.5.6 names each device's primaries — "Red , Green , and Blue for
///   `DeviceRGB` ; Cyan , Magenta , Yellow , and Black for `DeviceCMYK`" — so the screen reads the
///   first three and §10.8.3's simulated press the four. Every other key is Table 132's "any
///   colourant name", "\[t]he halftone corresponding to the colourant or colour component named by
///   the key": on the press a spot colourant of that name takes its entry's function, and one with
///   no entry takes `/Default`'s (ADR 3808).
/// - **any other dictionary or stream**, whose single `TransferFunction` applies to every
///   component. §10.6.5.6 used to say so in a sentence contrasting the two uses of a component
///   dictionary, and **erratum #311 strikes that whole paragraph**, so the reason is the one that
///   survives it: Table 52's parameter is "\[a] halftone screen for gray and colour rendering", one
///   per graphics state, and §10.6.5.6 opens by saying Type 5 is what exists for the other case —
///   "\[s]ome devices, particularly colour printers, require separate halftones for each individual
///   colourant". A halftone that is not Type 5 governs the rendering rather than a colourant, so
///   "the same component" in Tables 128 to 131 is every one of them.
///
/// `HalftoneName` needs no case of its own and the reason is the clause's: "\[i]f there is no
/// `HalftoneName` entry, **or if the requested halftone name does not exist on the device**, the
/// halftone's parameters may be defined by the other entries in the dictionary". This device has no
/// halftones of its own to name, so the second branch is always the one taken.
///
/// What the file stated and this reader could not read is pushed onto `repaired`, for the caller to
/// log at its content site: an `/HT` of another type or name, and a `TransferFunction` that is no
/// function.
fn halftone_transfer(
    document: &Document,
    state: &Dictionary,
    repaired: &mut Vec<&'static RepairClass>,
) -> Option<HalftoneTransfer> {
    let entry = document.get_key(state, "HT");
    if entry.is_null() {
        return None;
    }
    if let Some(name) = entry.as_name() {
        // Table 57 gives this entry exactly one name. Any other is a halftone nobody defined, and
        // leaving the parameter alone is what an unreadable state means everywhere else here.
        if name.as_bytes() != b"Default" {
            repaired.push(&crate::repair::HALFTONE_UNREADABLE);
        }
        return (name.as_bytes() == b"Default").then(HalftoneTransfer::default);
    }
    let halftone = match &entry {
        Object::Dictionary(dict) => dict.clone(),
        Object::Stream(stream) => stream.dict.clone(),
        _ => {
            repaired.push(&crate::repair::HALFTONE_UNREADABLE);
            return None;
        }
    };
    if document.integer_key(&halftone, "HalftoneType") == Some(5) {
        // "Its keys shall be name objects representing the names of individual colourants or
        // colour components", and "Default" is "[a] halftone that shall be used for any colourant
        // or colour component that does not have an entry of its own".
        // The screen reads §10.6.5.6's `DeviceRGB` names and the simulated press its CMYK
        // device's, and a spot colourant takes `/Default` (ADR 3769). `/Default` is read once,
        // so an unreadable one is one repair however many components fall back to it.
        let default = component_transfer(
            document,
            &document.resolve(&document.get_key(&halftone, "Default")),
            repaired,
        );
        let mut own = |colourant: &str| match document.get_key(&halftone, colourant) {
            Object::Null => default.clone(),
            named => component_transfer(document, &named, repaired),
        };
        let process = ["Cyan", "Magenta", "Yellow", "Black"].map(&mut own);
        // Table 132's other keys are the dictionary's own, and the press's four are read above;
        // what is left names a colourant, which on the press is a spot colourant. `Red`, `Green`
        // and `Blue` are among them — §10.6.5.6 calls them primaries only "for DeviceRGB", and on
        // a CMYK device a colourant of those names is a spot one — and the screen reads its three
        // out of the same list, so each entry is read once.
        let named: Vec<(Arc<[u8]>, Component)> = halftone
            .iter()
            .filter(|(key, _)| {
                !matches!(
                    key.as_bytes(),
                    b"Type"
                        | b"HalftoneType"
                        | b"HalftoneName"
                        | b"Default"
                        | b"Cyan"
                        | b"Magenta"
                        | b"Yellow"
                        | b"Black"
                )
            })
            .map(|(key, value)| {
                (
                    Arc::<[u8]>::from(key.as_bytes()),
                    component_transfer(document, &document.resolve(value), repaired),
                )
            })
            .collect();
        let additive = [b"Red".as_slice(), b"Green", b"Blue"].map(|colourant| {
            named
                .iter()
                .find(|(name, _)| name.as_ref() == colourant)
                .map_or_else(|| default.clone(), |(_, component)| component.clone())
        });
        return Some(HalftoneTransfer {
            additive,
            process,
            nonprimary: default,
            named,
        });
    }
    Some(HalftoneTransfer::every(&component_transfer(
        document, &entry, repaired,
    )))
}

/// One halftone dictionary's `TransferFunction`, for the component or components it governs.
///
/// ISO 32000-2 §10.6.5.2, Table 128, and Tables 129 to 131 say the same in the same words:
///
/// > ( Optional ) A transfer function, which overrides the current transfer function in the
/// > graphics state for the same component.
///
/// > The name Identity may be used to specify the identity function.
///
/// An absent entry is the clause's `Optional` and no repair; one present and unreadable is pushed
/// onto `repaired`, and so is a Type 5 component that is no halftone.
fn component_transfer(
    document: &Document,
    halftone: &Object,
    repaired: &mut Vec<&'static RepairClass>,
) -> Component {
    let dict = match halftone {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        Object::Null => return Component::Unsaid,
        _ => {
            repaired.push(&crate::repair::HALFTONE_UNREADABLE);
            return Component::Unsaid;
        }
    };
    let entry = document.get_key(dict, "TransferFunction");
    if entry.is_null() {
        return Component::Unsaid;
    }
    if let Some(name) = entry.as_name() {
        // `Identity` is the only name Table 128 gives this entry; another names a function this
        // file did not supply, which is the `/TR` case one clause up and takes the same answer.
        if name.as_bytes() == b"Identity" {
            return Component::Identity;
        }
        repaired.push(&crate::repair::HALFTONE_TRANSFER_FUNCTION_UNREADABLE);
        return Component::Unsaid;
    }
    if let Ok(function) = crate::function::Function::parse(document, &entry) {
        Component::Function(Arc::new(function))
    } else {
        repaired.push(&crate::repair::HALFTONE_TRANSFER_FUNCTION_UNREADABLE);
        Component::Unsaid
    }
}

impl Interpreter<'_> {
    /// Says which of Table 57's black-generation entries a graphics state stated and this reader
    /// could not take as a function — [`Unsupported::UnreadableBlackGeneration`].
    ///
    /// `label` names the state: the `/ExtGState` resource a `gs` named, or the shading pattern
    /// whose own `/ExtGState` it is (Table 75). Nothing is said inside an uncoloured figure, where
    /// §8.6.8 has the entries "ignored", nor in content a reader cannot see.
    pub(super) fn note_unreadable_black_generation(
        &mut self,
        label: &str,
        unreadable: Vec<String>,
    ) {
        if self.uncoloured || self.is_hidden() {
            return;
        }
        for sentence in unreadable {
            self.note(Unsupported::UnreadableBlackGeneration {
                detail: format!("{label}: {sentence}"),
            });
        }
    }
}

/// An entry's number, where it is one an `f32` holds.
fn finite_number(entry: &Object) -> Option<f32> {
    entry.as_number().and_then(finite)
}

/// Applies an `/ExtGState` resource.
impl Interpreter<'_> {
    /// Table 57's entry `key` of `dict`, read by `read`.
    ///
    /// An absent entry leaves its parameter as it was, and is no repair: ISO 32000-2 §8.4.5,
    ///
    /// > All entries need not be present for every invocation of the gs operator
    ///
    /// and "parameter values established in previous invocations persist until explicitly
    /// overridden". A present entry `read` cannot take is of a type Table 57 does not give it: it
    /// is ignored the same way, and the page says so.
    fn typed_entry<T>(
        &mut self,
        dict: &Dictionary,
        key: &str,
        read: impl FnOnce(&Object) -> Option<T>,
    ) -> Option<T> {
        let entry = self.document.get_key(dict, key);
        let value = read(&entry);
        if value.is_none() && !matches!(entry, Object::Null) {
            self.say_repair(&crate::repair::GRAPHICS_STATE_ENTRY_OF_THE_WRONG_TYPE);
        }
        value
    }

    /// [`Self::typed_entry`] for an entry Table 57 types as an integer, which a real of integral
    /// value states as well (ADR 9716).
    fn integer_entry(&mut self, dict: &Dictionary, key: &str) -> Option<i64> {
        let document = self.document;
        self.typed_entry(dict, key, |entry| {
            document.integer(entry, pdf_syntax::Site::WholeFile)
        })
    }

    /// An alpha constant `/CA` or `/ca`, which ISO 32000-2 §11.3.7.2 bounds:
    ///
    /// > All of the shape and opacity inputs shall have values in the range 0.0 to 1.0
    /// > (inclusive), with a default value of 1.0.
    ///
    /// A value outside it is read as the nearer end, and the page says so.
    fn alpha_constant(&self, stated: f64) -> f32 {
        if !(0.0..=1.0).contains(&stated) {
            self.record_repair(&crate::repair::ALPHA_CONSTANT_OUT_OF_RANGE);
        }
        clamp_unit(stated)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Table 57 read once, entry by entry, in the table's own order — which is where a \
                  reader looking for \"does this tree read /SA\" should find the answer"
    )]
    pub(super) fn apply_ext_gstate(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        state: &mut GraphicsState,
        in_text: bool,
    ) {
        let Some(name) = name_at(operands, 0) else {
            return;
        };
        // Table 56 makes `gs`'s operand "the name of a graphics state parameter dictionary in
        // the ExtGState subdictionary of the current resource dictionary", and where the
        // subdictionary has no such key every parameter it would have set stays at whatever the
        // last one left — an alpha, a blend mode, a soft mask, a dash pattern. That is a
        // *wrong* graphics state rather than a missing mark, which is the harder of the two to
        // see on a page and the better reason to say so.
        let Some(dict) = self.resource(resources, "ExtGState", &name) else {
            self.note_missing_state_resource("ExtGState", &name, "is not in /ExtGState");
            return;
        };
        // §8.4.5 makes the value "a graphics state parameter dictionary whose contents specify
        // the values of one or more graphics state parameters"; anything else specifies none.
        let Some(dict) = dict.as_dict() else {
            self.note_missing_state_resource("ExtGState", &name, "is not a dictionary");
            return;
        };

        // Table 57's pair is graphics state, saved by q/Q, and it is read at the paint that
        // converts a `DeviceRGB` colour (§11.7.5.3), never here.
        //
        // **Skipped inside an uncoloured figure**: `/BG`, `/BG2`, `/UCR` and `/UCR2` are in
        // §8.6.8's list of entries a `d1` glyph description or an uncoloured tiling pattern's
        // stream "shall be ignored", and the pair decides how the colour the caller supplies is
        // converted into a `DeviceCMYK` group.
        let label = format!("/{}", String::from_utf8_lossy(name.as_bytes()));
        if !self.uncoloured {
            let read =
                BlackGeneration::read(self.document, dict, state.black_generation.as_deref());
            state.black_generation = read.pair;
            self.note_unreadable_black_generation(&label, read.unreadable);
        }
        // Table 111 has a `d1` glyph description ignore "colour-related parameters including
        // transparency" (see [`Interpreter::shape_only_glyph`]): Table 57's `/CA`, `/ca`, `/BM`,
        // `/SMask`, `/AIS` and `/TK` are skipped there, and the rest of the dictionary applies.
        let transparency = !self.shape_only_glyph;
        if transparency && let Some(alpha) = self.typed_entry(dict, "ca", Object::as_number) {
            state.fill_alpha = self.alpha_constant(alpha);
        }
        if transparency && let Some(alpha) = self.typed_entry(dict, "CA", Object::as_number) {
            state.stroke_alpha = self.alpha_constant(alpha);
        }
        // Table 57 `/D`: the line dash pattern, "expressed as an array of the form
        // [ dashArray dashPhase ]". The same pattern the `d` operator sets, written as a
        // real array rather than as flattened operands.
        if let Some(entry) = self.document.get_key(dict, "D").as_array()
            && let Some(items) = entry.first().map(|item| self.document.resolve(item))
            && let Some(items) = items.as_array()
        {
            // One reading with `d`'s (`read_dash`): an element or a phase that is not a number
            // sets nothing and is reported (ADR 3335).
            match read_dash(
                items
                    .iter()
                    .map(|item| self.document.resolve(item).as_number()),
                entry.get(1).map_or(DashPhase::Absent, |item| {
                    DashPhase::of(self.document.resolve(item).as_number())
                }),
            ) {
                Some((array, phase)) => apply_dash(array, phase, &mut state.stroke),
                None => self.note(Unsupported::Operator {
                    operator: format!("/D{DASH_NOT_NUMBERS}"),
                }),
            }
        }
        // Table 57's `/LC`, `/LJ` and `/ML`: the same three parameters `J`, `j` and `M` set,
        // through the other of §8.4.1 NOTE 1's two routes. `issue16287.pdf`, `issue7878.pdf`
        // and `extgstate.pdf` set all three this way, and none of them reached the stroke.
        if let Some(code) = self.integer_entry(dict, "LC") {
            state.stroke.cap = line_cap(code);
        }
        if let Some(code) = self.integer_entry(dict, "LJ") {
            state.stroke.join = line_join(code);
        }
        if let Some(limit) = self.typed_entry(dict, "ML", finite_number) {
            state.stroke.miter_limit = miter_limit(limit);
        }
        self.apply_ext_gstate_font(dict, state);
        // Table 57's `/LW`, which §8.4.1's NOTE 1 makes the second route to the same
        // parameter the `w` operator sets — so it is clipped into range by §8.4.1's own
        // sentence, exactly as `run.rs`'s `w` is, and for the reason written there.
        if let Some(width) = self.typed_entry(dict, "LW", finite_number) {
            state.stroke.width = width.max(0.0);
        }
        // Table 57's `/SA`: §10.7.5's automatic stroke adjustment. What it changes here is
        // the one rule of that clause a display can state exactly — a line under half a
        // device pixel wide "shall be rendered as a single-pixel line" — which
        // `Stroke::device_width` applies once for every rasteriser, since only a backend knows
        // the resolution. The clause's other half, adjusting a stroke's *coordinates* to the
        // pixel grid for uniform thickness, is declined: ADR 0028 made that argument and
        // ADR 0848 measured it, on a ladder of one width at eight sub-pixel placements, where
        // this device holds the clause's own thickness bound to 0.0039 of a device pixel and
        // the one reference that grid-fits holds it to 0.4000. The ledger's §10.7.5 row has
        // the ladder, the population and why the status stays `partial` all the same.
        if let Some(adjust) = self.typed_entry(dict, "SA", boolean) {
            state.stroke.adjust = adjust;
        }
        // Table 57's `/TR` and `/TR2`: §10.5's transfer function. `Transfer::read` answers `None`
        // for a state that names neither and `Some(None)` for one that names `/Identity` or
        // `/Default` — a state that turns an inherited transfer *off* rather than one that says
        // nothing, which are different things and only one of them clears the field.
        //
        // **Skipped inside an uncoloured figure**, which §8.6.8 requires. The clause names both
        // entries in the list it applies to a `d1` glyph description and to an uncoloured tiling
        // pattern's stream: "[a]ll of the following entries, if present in the graphics state
        // parameter dictionary of a gs operator shall be ignored" — `TR`, `TR2`, `BG`, `BG2`,
        // `UCR`, `UCR2`, `HT` and `UseBlackPtComp`. A transfer function is a colour mapping and
        // such a figure's colour is "specified separately each time [it is] used", so honouring one
        // here would let the cell decide a colour the caller supplies.
        //
        // Table 57's `/HT` is read here too, and for one entry of it: §10.5's second bullet makes
        // a halftone dictionary the other place a transfer function is stated, and says that one
        // "shall override the corresponding one specified by the current transfer function
        // parameter in the graphics state". The screen it is written beside is §10.6's and this
        // device performs none of it; see [`TransferState`] for why the two part company.
        if !self.uncoloured {
            let mut moved = false;
            match Transfer::read(self.document, dict) {
                // `Unsaid` is also the answer for an entry this reader cannot make sense of,
                // which leaves the transfer in force as it was: the file stated one.
                Stated::Unsaid => {
                    if dict.get("TR").is_some() || dict.get("TR2").is_some() {
                        self.say_repair(&crate::repair::TRANSFER_FUNCTION_UNREADABLE);
                    }
                }
                Stated::None => {
                    state.transfer.stated = None;
                    moved = true;
                }
                Stated::Set(transfer) => {
                    state.transfer.stated = Some(Arc::new(transfer));
                    moved = true;
                }
            }
            let mut repaired = Vec::new();
            if let Some(halftone) = halftone_transfer(self.document, dict, &mut repaired) {
                state.transfer.halftone = halftone;
                moved = true;
            }
            for class in repaired {
                self.record_repair(class);
            }
            if moved {
                state.transfer.compose();
            }
        }
        // Table 57's `/FL`: §10.7.2's flatness tolerance, read here and discarded. The clause
        // grants that outright rather than leaving it to a judgement about devices —
        //
        // > PDF processors may choose to ignore any flatness tolerance specified within a PDF
        // > file.
        //
        // — and this one does, because the tolerance "controls the maximum permitted distance in
        // device pixels between the mathematically correct path and an approximation constructed
        // from straight line segments", and no curve in this tree is approximated by a number the
        // document states: each backend flattens at its own device resolution, which is the only
        // place the pixel the clause measures in exists.
        //
        // **Discarded here for the same reason `run.rs` discards `i`, which is the other of
        // §8.4.1 NOTE 1's two routes to this one parameter.** §10.7.2 makes them equals —
        // flatness "may be specified as the operand of the i operator ... or as the value of the
        // FL entry in a graphics state parameter dictionary" — so a permission taken on one route
        // is taken on both, and the read is what says this entry was looked at and let go rather
        // than never looked for.
        let _ = self.document.get_key(dict, "FL");
        // Table 57's `/SM`: §10.7.3's smoothness tolerance, "the maximum error tolerance for
        // rendering shadings", expressed "as a fraction of the range of each colour
        // component". It decides how finely a shading's colour function is sampled, and only
        // upwards — see `Ramp::resolution_for`, where the clause's own "each output device
        // may have internal limits" is what keeps this device's 1/256 for the coarser
        // requests. 23 corpus documents state one; most say 0.02 and five say 0.002.
        if let Some(tolerance) = self.typed_entry(dict, "SM", finite_number) {
            state.smoothness = Some(tolerance);
        }
        // Table 57's `/OP`, `/op` and `/OPM`: §8.6.7's two overprint parameters and the
        // overprint mode. `/OP` sets both "unless there is also an op entry in the same
        // graphics state parameter dictionary, in which case the OP entry shall set only the
        // overprint parameter for stroking", and `/op`, where absent, takes `/OP`'s value —
        // so the two entries of one dictionary are read together rather than one after the
        // other. §8.6.7's own condition keeps them from changing a pixel on this device's
        // three additive colourants; what they decide is §11.7.4.3's special blend mode
        // inside a transparency group compositing in four components, which is a group space
        // rather than a device one. See [`Interpreter::overprint_blend`] and ADR 1157.
        let stroking = self.typed_entry(dict, "OP", boolean);
        let filling = self.typed_entry(dict, "op", boolean);
        if let Some(overprint) = stroking {
            state.overprint_stroking = overprint;
        }
        if let Some(overprint) = filling.or(stroking) {
            state.overprint_filling = overprint;
        }
        if let Some(mode) = self.document.integer_key(dict, "OPM") {
            state.overprint_mode = mode;
        }
        // ISO 32000-2 §8.6.5.9 and its table entry: `/UseBlackPtComp` takes ON, OFF or
        // Default, and a rendering intent of AbsColorimetric forces it off regardless.
        //
        // Both are skipped inside an uncoloured figure. §8.6.8 lists the `/ExtGState` entries
        // such a stream may not set, and this tree reads every one of them behind the same
        // guard: `/UseBlackPtComp` by name, `/RI` because the `ri` operator that sets the same
        // parameter is on the operator half of the same list, `/BG`, `/BG2`, `/UCR` and `/UCR2`
        // at the top (they convert a colour into a `DeviceCMYK` group, §10.4.2.4), and `/TR`
        // and `/TR2` above (ADR 0204) with `/HT` beside them (ADR 0505). The rest of this
        // dictionary is not colour and still applies — the line width §9.6.4 asks a glyph
        // description to set explicitly among it.
        if !self.uncoloured {
            if let Object::Name(value) = self.document.get_key(dict, "UseBlackPtComp") {
                state.use_black_pt_comp = match value.as_bytes() {
                    b"ON" => BlackPoint::On,
                    b"OFF" => BlackPoint::Off,
                    _ => BlackPoint::Default,
                };
            }
            // §8.6.5.8's second route to the intent: "the RI entry in a graphics state
            // parameter dictionary". Every name is kept rather than only the absolute one,
            // because §8.6.5.9's override is asked of the intent in force when an object is
            // painted — so a `/RI` naming any other intent has to *replace* an absolute one
            // rather than leave a decision the previous one made standing.
            if let Object::Name(intent) = self.document.get_key(dict, "RI") {
                state.intent = Intent::read(intent.as_bytes());
            }
        }
        if !transparency {
            return;
        }
        let blend_entry = self.document.get_key(dict, "BM");
        if let Some(blend) = stated_blend_mode(self.document, &blend_entry) {
            state.blend = blend;
        }
        // §11.6.3 gives `Normal` as the fallback of the array form alone; a single name outside
        // Tables 134 and 135 is a value Table 57 does not admit, drawn as `Normal` and said
        // (ADR 3392).
        if let Object::Name(stated) = &blend_entry
            && known_blend_mode(stated.as_bytes()).is_none()
        {
            self.record_repair(&crate::repair::BLEND_MODE_UNKNOWN);
            self.note(Unsupported::UnknownBlendMode {
                detail: format!(
                    "{label} states /BM /{}",
                    String::from_utf8_lossy(stated.as_bytes())
                ),
            });
        }

        // §9.3.8, `/TK`: the ninth text state parameter, and the only one with no operator.
        // "Any TK value in a graphics state parameter dictionary installed using the gs
        // operator shall be ignored between the BT and ET operators delimiting a text
        // object" — so a `gs` inside a text object sets everything else here and not this.
        if !in_text && let Object::Boolean(knockout) = self.document.get_key(dict, "TK") {
            state.text.knockout = knockout;
        }

        // §11.6.4.3's `/AIS`, Table 57's "alpha source flag": whether the soft mask and
        // §11.6.4.4's two constants state shape or opacity.
        //
        // > This is a boolean flag, set with the AIS ("alpha is shape") entry in a graphics
        // > state parameter dictionary (8.4.5, "Graphics state parameter dictionaries"): true
        // > if the soft mask contains shape values, false for opacity.
        //
        // Alpha is the product `α = f × q` (§11.3.7.1), so which of the two a value is called
        // changes nothing anywhere the product is all that is used — and until ADR 0234 that
        // was everywhere this tree draws, because §11.4.6's groups were reported. It is not
        // now: a knockout element's shape is built by *removing* the mask and the constant
        // under `/AIS false`, and under true the drawn alpha already is the shape, because
        // §11.6.4.2 gives an elementary object an intrinsic opacity of 1.0 and this entry
        // takes the other two opacity inputs away. Both readings are drawn; see
        // `transparency::shape::stated_shape`.
        //
        // So the flag is read, and both records of it are kept, with two scopes.
        // `state.alpha_is_shape` is the parameter itself — set either way here, bounded by
        // `q`/`Q` like everything else in the struct — and `self.readings` is the question a
        // *group* asks when it closes, "which reading did my elements paint under", which is a
        // history rather than a value and is therefore accumulated within one scope's run and
        // kept to one reading by sealing what was painted under the other (ADR 0327, ADR 1319).
        // `issue18032.pdf` states the entry inside a form whose group draws nothing, which is
        // why the record is a scope's and not the page's.
        if let Object::Boolean(flag) = self.document.get_key(dict, "AIS") {
            state.alpha_is_shape = flag;
            self.note_alpha_source(flag);
        }

        // §11.6.4.3's soft mask: an independent source of shape or opacity, defined by a
        // transparency group and applied to every object painted while it is in force.
        match crate::soft_mask::entry_with_output_intent(
            self.document,
            dict,
            (self.presses, &self.page_resources),
            (self.output_intent.as_ref(), self.grey),
        ) {
            crate::soft_mask::SoftMaskEntry::Unsaid => {}
            crate::soft_mask::SoftMaskEntry::None => state.soft_mask = None,
            crate::soft_mask::SoftMaskEntry::Mask(request) => {
                state.soft_mask = self.build_soft_mask(&request, state);
            }
            crate::soft_mask::SoftMaskEntry::Unusable(detail) => {
                state.soft_mask = None;
                self.note(Unsupported::SoftMask {
                    detail: format!("/{name}: {detail}"),
                });
            }
        }
    }
}

/// Clamps a value to `0.0..=1.0` as an `f32`.
fn clamp_unit(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to 0.0..=1.0 before narrowing, so the conversion is exact"
    )]
    {
        // not a repair: its one caller has logged a value outside the range as
        // `ALPHA_CONSTANT_OUT_OF_RANGE` before it is clamped here.
        value.clamp(0.0, 1.0) as f32
    }
}

/// What a `/BM` entry sets the blend mode to — ISO 32000-2 §11.6.3 — or `None` where the value is
/// neither of the two forms Table 57 gives it, which leaves the mode in force alone.
fn stated_blend_mode(document: &Document, entry: &Object) -> Option<BlendMode> {
    match entry {
        Object::Name(name) => Some(blend_mode(name.as_bytes())),
        // §11.6.3, of the deprecated array form: a processor "shall use the first blend mode in
        // the array that it recognizes (or Normal if it recognizes none of them)". The first
        // *name* is not the first recognised one — `[/FooBar /Multiply]` names a mode this reader
        // knows in second place — so the recognition test has to be inside the search rather than
        // after it.
        Object::Array(items) => Some(
            items
                .iter()
                .map(|item| document.resolve(item))
                .filter_map(|item| item.as_name().map(|name| name.as_bytes().to_vec()))
                .find_map(|name| known_blend_mode(&name))
                // not a repair: §11.6.3's own reading of the array form, "or Normal if it
                // recognizes none of them".
                .unwrap_or(BlendMode::Normal),
        ),
        _ => None,
    }
}

/// How many resource dictionaries [`resources_blend`] reads for one group before it stops: a cost
/// guard, and it answers `true` there, because what it decides is whether a mask group needs the
/// construction that is exact under every blend mode (ADR 1342).
const BLEND_SEARCH_DICTIONARIES: usize = 256;

/// Whether content drawn under `resources` can reach a blend mode other than `Normal` — ISO
/// 32000-2 §11.6.3: a `/BM` in an `/ExtGState` of any resource dictionary `crate::resource_walk`
/// yields beneath them — a form's, a tiling pattern's, a Type 3 font's and each of its glyph
/// descriptions' (Errata Collection 3's Issue #128, ADR 3645) — or in a shading pattern's own
/// `/ExtGState` (Table 76).
///
/// An upper bound, and the safe one for its caller: it does not check that a `gs` names the state
/// or that a mark follows it, so a group it answers `true` for may blend nowhere, and is then drawn
/// by a construction that is exact without a blend mode too. For the same reason a walk cut by its
/// depth bound or by [`BLEND_SEARCH_DICTIONARIES`] answers `true`.
pub(crate) fn resources_blend(document: &Document, resources: &Dictionary) -> bool {
    let blends = |state: &Object| {
        state.as_dict().is_some_and(|state| {
            stated_blend_mode(document, &document.get_key(state, "BM"))
                .is_some_and(|blend| blend != BlendMode::Normal)
        })
    };
    let mut walk = ResourceWalk::new(document, resources);
    for (read, resources) in walk.by_ref().enumerate() {
        if read >= BLEND_SEARCH_DICTIONARIES {
            return true;
        }
        let states = document.get_key(&resources, "ExtGState");
        let in_states = states.as_dict().is_some_and(|states| {
            states
                .iter()
                .any(|(_, state)| blends(&document.resolve(state)))
        });
        // A shading pattern states a graphics state of its own, Table 76's `/ExtGState`.
        let patterns = document.get_key(&resources, "Pattern");
        let in_patterns = patterns.as_dict().is_some_and(|patterns| {
            patterns.iter().any(|(_, pattern)| {
                document
                    .resolve(pattern)
                    .as_dict()
                    .is_some_and(|pattern| blends(&document.get_key(pattern, "ExtGState")))
            })
        });
        if in_states || in_patterns {
            return true;
        }
    }
    walk.truncated()
}

/// Maps a PDF blend mode name, taking `Normal` for anything this reader does not know.
///
/// `Normal` and `Compatible` are the two names that mean it deliberately. §11.6.3 gives `Normal`
/// to an array none of whose names is recognised; a single name outside Tables 134 and 135 is a
/// value the clause does not admit, read as `Normal` too, and [`known_blend_mode`] is how the
/// callers tell the two apart.
pub(super) fn blend_mode(name: &[u8]) -> BlendMode {
    // A name the tables do not list is logged by both readers of a single name as
    // `BLEND_MODE_UNKNOWN`, at the content site of the stream that set it.
    known_blend_mode(name).unwrap_or(BlendMode::Normal)
}

/// Maps a PDF blend mode name, or `None` where the name is not one Table 134 or 135 lists.
pub(super) fn known_blend_mode(name: &[u8]) -> Option<BlendMode> {
    Some(match name {
        b"Normal" | b"Compatible" => BlendMode::Normal,
        b"Multiply" => BlendMode::Multiply,
        b"Screen" => BlendMode::Screen,
        b"Overlay" => BlendMode::Overlay,
        b"Darken" => BlendMode::Darken,
        b"Lighten" => BlendMode::Lighten,
        b"ColorDodge" => BlendMode::ColorDodge,
        b"ColorBurn" => BlendMode::ColorBurn,
        b"HardLight" => BlendMode::HardLight,
        b"SoftLight" => BlendMode::SoftLight,
        b"Difference" => BlendMode::Difference,
        b"Exclusion" => BlendMode::Exclusion,
        b"Hue" => BlendMode::Hue,
        b"Saturation" => BlendMode::Saturation,
        b"Color" => BlendMode::Color,
        b"Luminosity" => BlendMode::Luminosity,
        _ => return None,
    })
}

/// A boolean entry's value: Table 57's `/SA`, `/OP` and `/op`.
fn boolean(entry: &Object) -> Option<bool> {
    match entry {
        Object::Boolean(flag) => Some(*flag),
        _ => None,
    }
}
