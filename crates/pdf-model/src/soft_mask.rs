//! Reading a graphics state's `/SMask` (ISO 32000-2 §11.6.5.1, Table 142).
//!
//! This module answers *what the dictionary says*; running the group it names is
//! `crate::content`'s job, because evaluating a transparency group means running the
//! interpreter — the same reason a Type 3 font lives there rather than in `pdf-font`.
//!
//! The two halves are kept apart for the reason `crate::image`'s `soft_mask_entry` is: a
//! key is read once, and what it means is decided in one place, so a report cannot outlive
//! the gap it describes.

use std::sync::Arc;

use pdf_render::{Color, SoftMaskKind, Transfer};
use pdf_syntax::{Dictionary, Document, Object, Stream};

use crate::colour::{
    ColourSpace, Compositing, DeviceSpots, GreyReading, GreyRoute, InkScale, NoPress, Plane,
    Presses, Reading,
};
use crate::function::Function;
use crate::icc::Rendering;

/// What a `gs` dictionary's `/SMask` entry holds, once read.
#[derive(Debug)]
pub(crate) enum SoftMaskEntry {
    /// Absent: the dictionary does not set the soft mask, and the one in force stays.
    ///
    /// ISO 32000-2 §8.4.5:
    ///
    /// > The results of gs shall be cumulative; parameter values established in previous
    /// > invocations persist until explicitly overridden.
    ///
    /// Removing a mask is the name `/None`'s alone (ADR 3389).
    Unsaid,
    /// The name `/None`.
    ///
    /// §11.6.4.3: "The name None may be specified in place of a soft-mask dictionary,
    /// denoting the absence of a soft mask. It shall also mean that any existing mask shall
    /// be removed from the current graphics state."
    None,
    /// A soft-mask dictionary this crate can evaluate.
    Mask(Box<SoftMaskRequest>),
    /// Present, and something about it is not usable, with what.
    Unusable(String),
}

/// A soft-mask dictionary, resolved as far as it can be without running its group.
#[derive(Debug)]
pub(crate) struct SoftMaskRequest {
    /// Table 142's `/G`: "A transparency group `XObject` … that shall be used as the source
    /// of alpha or colour values for deriving the mask."
    pub group: Arc<Stream>,
    /// The object `/G` names, where it is a reference (§7.3.10), so that a repair made inside
    /// the group is logged at the group's own content site, as one inside a form is.
    pub group_id: Option<pdf_syntax::ObjectId>,
    /// Which of §11.5's two derivations applies, with `/BC` already resolved for the
    /// luminosity one.
    pub kind: SoftMaskKind,
    /// Everything between the group's rendered channel and the mask value: §11.5.3's
    /// remaining arithmetic composed with Table 142's `/TR`, or `None` where that
    /// composition is the identity.
    pub transfer: Option<Transfer>,
    /// What the group's elements are painted in: the ink [`ink_scale`] decides for a device
    /// space, the component of a one-component CIE-based space (`GreyRoute::of`), the three
    /// components of a three-component one (`RgbRoute::of`), or the device's three channels.
    pub compositing: Compositing,
    /// §11.5.3's `Y` of a group painted in a CIE-based space's components — the three curves
    /// the backend sums, or a grid it interpolates over three components or four; `None`
    /// where the channels hold a grey or a device colour and the luminosity is the clause's
    /// device branch.
    pub luminance: Option<pdf_render::Luminance>,
    /// The backdrop §11.4.7's *second* raster composites onto, where the group's blending
    /// colour space has four components; `None` for every other mask.
    ///
    /// Its presence is what asks `crate::content` to interpret the group a second time under
    /// [`Plane::Black`] — the commands themselves cannot be resolved here, because evaluating
    /// a transparency group means running the interpreter. `pdf_render::BlackHalf` is where
    /// the two meet.
    pub black_backdrop: Option<Color>,
    /// Everything about this mask §11.5.3 asks for and does not get, for the caller to report.
    pub departures: Vec<String>,
}

/// Reads `/SMask` from a graphics state parameter dictionary on a page whose §14.11.5 output
/// intent is `output_intent`.
///
/// `output_intent` is what `crate::content`'s `output_intent_space` answered for the page,
/// and it reaches the group's `/CS` through `ColourSpace::parse_with_output_intent` exactly
/// as it reaches a fill's space: a `/Luminosity` group stating `/CS /DeviceCMYK` on a page
/// whose intent is a four-component profile is composited in that press, and §11.5.3's `Y`
/// is the press's, rather than §10.4.2.3's approximation of an assumed one.
///
/// `grey` is what `DeviceGray` means beside that intent (`crate::colour::GreyReading`), which
/// reaches a group stating `/CS /DeviceGray` the same way.
///
/// `inherited` is the resource dictionary a group with none of its own draws from — the page's,
/// which is where `crate::content` runs such a group.
pub(crate) fn entry_with_output_intent(
    document: &Document,
    dict: &Dictionary,
    (presses, inherited): (&Presses, &Dictionary),
    (output_intent, grey): (Option<&ColourSpace>, GreyReading),
) -> SoftMaskEntry {
    match document.get_key(dict, "SMask") {
        // §7.3.9: an entry whose value is null is the same as an absent one.
        Object::Null => SoftMaskEntry::Unsaid,
        // Every other name is undefined here; `/None` is the only one Table 57 gives.
        Object::Name(name) if name.as_bytes() == b"None" => SoftMaskEntry::None,
        Object::Name(name) => SoftMaskEntry::Unusable(format!(
            "/SMask /{}, where Table 57 defines only /None",
            String::from_utf8_lossy(name.as_bytes())
        )),
        Object::Dictionary(mask) => {
            read(document, &mask, (presses, inherited), (output_intent, grey))
        }
        other => SoftMaskEntry::Unusable(format!("/SMask is {}", type_of(&other))),
    }
}

/// Reads a soft-mask dictionary's four entries.
fn read(
    document: &Document,
    mask: &Dictionary,
    (presses, inherited): (&Presses, &Dictionary),
    (output_intent, grey): (Option<&ColourSpace>, GreyReading),
) -> SoftMaskEntry {
    // Table 142's `/G` is required, and is a stream: a form XObject with a `/Group`.
    let group = document.get_key(mask, "G");
    let Some(group) = group.as_stream().cloned() else {
        return SoftMaskEntry::Unusable("/SMask has no /G transparency group".to_owned());
    };

    // The group's own attributes decide what `/BC` means and what compositing the mask
    // happens in. §11.6.5.1: "If the subtype S is Luminosity , the group attributes
    // dictionary shall contain a CS entry defining the colour space in which the
    // compositing computation is to be performed."
    let attributes = document.get_key(&group.dict, "Group");
    let space = attributes.as_dict().map_or(Object::Null, |attributes| {
        document.get_key(attributes, "CS")
    });

    // Table 142's `/S` is required and takes exactly two values.
    let subtype = document.get_key(mask, "S");
    let Some(subtype) = subtype.as_name().map(|name| name.as_bytes().to_vec()) else {
        return SoftMaskEntry::Unusable("/SMask has no /S subtype".to_owned());
    };
    let transfer = match transfer(document, mask) {
        Ok(transfer) => transfer,
        Err(detail) => return SoftMaskEntry::Unusable(detail),
    };

    let (kind, compositing, transfer, luminance, black_backdrop, departures) =
        match subtype.as_slice() {
            b"Alpha" => (
                SoftMaskKind::Alpha,
                Compositing::Device,
                transfer,
                None,
                None,
                Vec::new(),
            ),
            b"Luminosity" => luminosity(
                document,
                mask,
                &space,
                (presses, inherited),
                transfer.as_ref(),
                (output_intent, grey),
            ),
            other => {
                return SoftMaskEntry::Unusable(format!(
                    "/SMask /S /{}, where Table 142 defines /Alpha and /Luminosity",
                    String::from_utf8_lossy(other)
                ));
            }
        };

    SoftMaskEntry::Mask(Box::new(SoftMaskRequest {
        group,
        group_id: mask.get("G").and_then(Object::as_reference),
        kind,
        transfer,
        compositing,
        luminance,
        black_backdrop,
        departures,
    }))
}

/// One half of a four-component `/BC` backdrop, in the quantity that half's raster carries.
///
/// §11.6.5.1 gives the entry "n numbers, where n is the number of components in the colour space
/// specified by the CS entry", so a `DeviceCMYK` mask group's backdrop has four and each of
/// §11.4.7's two rasters composites onto the ones it holds. The rendering parameters are
/// `Rendering::compensating()` for the reason the press below is sampled under them — §11.7.5.3's
/// second bullet names them at a group's `Do` and a mask group has none — and §10.4.2.4's black
/// generation is `None` for the same reason: the clause names that pair at the moments a graphics
/// state exists, and `/BC` is a mask dictionary's entry rather than an object painted under one
/// (ADR 1207).
fn backdrop_half(
    half: Plane,
    press: &Arc<crate::colour::Press>,
    space: &ColourSpace,
    values: &[f32],
) -> Color {
    Color {
        a: 1.0,
        ..Compositing::Subtractive(half, Arc::clone(press), DeviceSpots::default()).paint(
            space,
            values,
            Rendering::compensating(),
            None,
        )
    }
}

/// Keep a failed cache access for the mask's report while choosing its fallback.
fn retain_refusal<T>(
    result: Result<Option<T>, NoPress>,
    refused: &mut Option<NoPress>,
) -> Option<T> {
    // not a repair: this reader's refusal is kept and reported, not a value the file states.
    result.unwrap_or_else(|error| {
        *refused = Some(error);
        None
    })
}

/// Reads everything §11.5.3's derivation needs of a `/Luminosity` mask, once its `/CS` and
/// its `/TR` are in hand.
///
/// Split out of [`read`] because it is the whole of the clause and [`read`] is the whole of
/// Table 142: the five values it answers with are one decision — which of §11.5.3's two
/// branches the group's colour space takes, and in which quantity its elements are therefore
/// painted — taken once and threaded into the compositing, the backdrop, the transfer table
/// and the report together.
fn luminosity(
    document: &Document,
    mask: &Dictionary,
    stated: &Object,
    (presses, inherited): (&Presses, &Dictionary),
    transfer: Option<&Transfer>,
    (output_intent, grey): (Option<&ColourSpace>, GreyReading),
) -> (
    SoftMaskKind,
    Compositing,
    Option<Transfer>,
    Option<pdf_render::Luminance>,
    Option<Color>,
    Vec<String>,
) {
    // §11.6.6 makes the group's `/CS` a colour space like any other — "[t]he colour space
    // into which colours shall be converted when painted into the group" — so a device
    // family named here means what §8.6.5.6's default and §14.11.5's intent say it means,
    // as it does for the page's own group. No resource dictionary: a group attributes
    // dictionary is not drawn from one, so a name here can only be a family's.
    let reading = Reading::new(output_intent).under_grey(grey);
    let space = ColourSpace::parse_under(document, stated, &Dictionary::new(), reading);
    // A `DeviceCMYK` group whose content blends is composited in its four components rather than
    // in one weighted channel: §11.3.5.2 applies a separable blend function to "corresponding
    // components of the colours 𝐶𝑟 , 𝐶𝑏 , and 𝐶𝑠 , expressed in additive form", and a weighted
    // average of four complements is not four of them. `colour::device_ink_press` is the carrier
    // and why it changes nothing but the blend (ADR 1342).
    let blended_ink = (space.as_ref().and_then(ink_scale) == Some(InkScale::Double)
        && group_blends(document, mask, inherited))
    .then(crate::colour::device_ink_press)
    .and_then(|press| press.luminance().map(|luminance| (press, luminance)));
    let scale = space
        .as_ref()
        .and_then(ink_scale)
        .filter(|_| blended_ink.is_none());
    let route = match (&space, scale) {
        (Some(space), None) => GreyRoute::of(space).map(Arc::new),
        _ => None,
    };
    // A three-component CIE-based space, composited in its own three components and weighed by
    // §11.5.3's device branch under A23 (ADR 2552). The route is asked of the interpretation's
    // cache rather than built here, for the reason [`entry`] gives.
    let mut refused = None;
    let additive = match (&space, scale, &route) {
        (Some(space), None, None) => retain_refusal(presses.rgb_route(space), &mut refused)
            .map(|route| (route, pdf_render::Luminance::device_rgb())),
        _ => None,
    };
    // And a space of **four** components, which §11.3.4 lists as a blending space and
    // §8.6.5.1 makes CIE-based. The group is painted in the press's own components —
    // §11.4.7's pair, one scope over — and weighed by EXAMPLE 2's formula for four inks,
    // the device branch A23 chose (ADR 2552). `None` where the interpretation may name no
    // further press (§11.7.2's budget) or the press is not a profile's, both of which
    // `luminosity_departure` then names; a poisoned table of presses is kept to be said as
    // itself (ADR 2170).
    //
    // A `/DeviceGray` group under a CMYK intent is that press's black ink alone
    // (`crate::colour::GreyReading`, ADR 2765), so it is composited in the same press: its own
    // greys arrive as `(0, 0, 0, 1 − gray)`, a `DeviceCMYK` group painted into it keeps its
    // inks, and EXAMPLE 2's weights give back the grey (ADR 2712).
    let in_press = four_component_profile(space.as_ref());
    let ink = match (in_press, scale, &route, &additive) {
        (Some(profile), None, None, None) => {
            // §11.7.5.3's second bullet names the parameters at a group's `Do`, and a
            // mask group has none: §11.6.5.1 states it in an `/SMask` dictionary and
            // §11.5.3 reduces it to one luminosity rather than painting it. So the press
            // is sampled under Table 51's initial intent with compensation, which is
            // what `Rendering::compensating()` is, and what the rest of this function
            // already passes for the same reason.
            retain_refusal(
                presses
                    .press_for_profile(profile, Rendering::compensating())
                    .map(Some),
                &mut refused,
            )
            // A press with no conversion in by its profile is not §11.3.4's bi-directional
            // space, so the group cannot be composited in it.
            .filter(|press| press.converts_in_by_profile())
            .map(|press| (press, pdf_render::Luminance::device_ink()))
        }
        _ => blended_ink,
    };
    let weighed = backdrop(document, mask, space.as_ref(), stated);
    // The black half's backdrop, where there is one: §11.6.5.1's `/BC` has four
    // components and each raster composites onto the ones it carries.
    let black_backdrop = ink.as_ref().zip(space.as_ref()).map(|((press, _), space)| {
        backdrop_half(
            Plane::Black,
            press,
            space,
            &backdrop_values(document, mask, space, stated),
        )
    });
    let backdrop = match (scale, &route, &additive, &ink, &space) {
        // The group's elements are painted in `1 − ink ÷ scale`, so its backdrop is
        // too: a backdrop and the elements composited onto it have to be the same
        // quantity, or the compositing is not the clause's.
        (Some(scale), _, _, _, _) => Color::grey(1.0 - (weighed / scale.factor()).min(1.0)),
        // And a one-component CIE-based group's elements are painted in the space's
        // own component, so `/BC` — "n numbers, where n is the number of components
        // in the colour space specified by the CS entry" — is that component.
        (None, Some(route), _, _, Some(space)) => {
            Color::grey(route.component_of(space, &backdrop_values(document, mask, space, stated)))
        }
        // And a three-component one's in its three components, which `/BC` states
        // as three numbers in that space.
        (None, None, Some((route, _)), _, Some(space)) => {
            let [a, b, c] = route.components_of(
                space,
                &backdrop_values(document, mask, space, stated),
                Rendering::compensating(),
            );
            Color::rgb(a, b, c)
        }
        // And a four-component group's chromatic half: §11.3.4's additive complements
        // of cyan, magenta and yellow, which is what that raster carries.
        (None, None, None, Some((press, _)), Some(space)) => backdrop_half(
            Plane::Chromatic,
            press,
            space,
            &backdrop_values(document, mask, space, stated),
        ),
        _ => Color {
            a: 1.0,
            ..space.as_ref().map_or(Color::BLACK, |space| {
                space.to_rgb(&backdrop_values(document, mask, space, stated))
            })
        },
    };
    let compositing = match (scale, &route, &additive, &ink) {
        (Some(scale), _, _, _) => Compositing::Luminosity(scale),
        (None, Some(route), _, _) => Compositing::Calibrated(Arc::clone(route)),
        (None, None, Some((route, _)), _) => Compositing::Additive(Arc::clone(route)),
        (None, None, None, Some((press, _))) => {
            // No spot plane: §11.7.3's "spot colours shall not be available in a transparency
            // group XObject that is used to define a soft mask".
            Compositing::Subtractive(Plane::Chromatic, Arc::clone(press), DeviceSpots::default())
        }
        (None, None, None, None) => Compositing::Device,
    };
    // Asked of the compositing that was chosen rather than of the space alone: §11.6.5.1
    // makes the `/CS` "the colour space in which the compositing computation is to be
    // performed", so the departure is a CIE-based space this tree did *not* composite in its
    // own components, whatever the reason.
    let own_components = matches!(
        compositing,
        Compositing::Calibrated(_) | Compositing::Additive(_) | Compositing::Subtractive(..)
    );
    let mut departures = mask_departures(space.as_ref(), own_components, refused);
    departures.extend(table_142_faults(document, mask, stated, space.as_ref()));
    let transfer = match scale {
        Some(scale) => derivation(scale, transfer),
        // A one-component CIE-based group's channel holds its component, which the device
        // branch takes as the grey itself; a three- or four-component group's luminosity is
        // read off its components *before* this table. Either way the table is Table 142's
        // `/TR` alone.
        None => transfer.cloned(),
    };
    let luminance = match (additive, ink) {
        (Some((_, luminance)), _) | (None, Some((_, luminance))) => Some(luminance),
        (None, None) => None,
    };
    (
        SoftMaskKind::Luminosity { backdrop },
        compositing,
        transfer,
        luminance,
        black_backdrop,
        departures,
    )
}

/// Whether a mask's group can reach a blend mode other than `Normal`, as far as its resources say
/// (ISO 32000-2 §11.6.3) — `crate::content`'s `resources_blend`, over Table 142's `/G`.
///
/// Asked before the group is interpreted because it decides what the group's elements are painted
/// in; a group stating no resources draws from `inherited`, as `crate::content` runs it. A blend
/// mode the walk cannot see is still reported by `crate::content` after the run, as a group
/// composited on one weighted channel.
fn group_blends(document: &Document, mask: &Dictionary, inherited: &Dictionary) -> bool {
    let Some(group) = document.get_key(mask, "G").as_stream().cloned() else {
        return false;
    };
    let own = document.get_key(&group.dict, "Resources");
    // A `/Resources` of another type is `FORM_RESOURCES_NOT_A_DICTIONARY`, logged where the group
    // is run; this only asks ahead what that run will draw from.
    let resources = own.as_dict().unwrap_or(inherited);
    crate::content::resources_blend(document, resources)
}

/// Everything left between a scaled mask channel and the value §11.5.3 derives from it.
///
/// The group is painted in `1 − ink ÷ scale` so that the compositing happens on the ink
/// itself; what remains is [`InkScale::mask_value`] — §10.4.2.3's `1 − min(1, ink)` with the
/// `min` where §11.5.3 puts it, *after* the group has been composited — and then Table 142's
/// `/TR`, which §11.5.3 puts last of all:
///
/// > Following this conversion, the result shall be passed through a separately specified
/// > transfer function, allowing the masking effect to be customised.
///
/// The two are composed into one table rather than applied in turn, and the reason is not
/// economy. A backend that can express a luminosity mask *natively* — `render-raster` does —
/// takes a backdrop colour and a 256-entry table and computes the luminosity in a shader of
/// its own, so a second arithmetic step outside the table would be a step the CPU oracle
/// takes and the graphics device does not. Composed here, both backends are handed the same
/// 256 bytes and cannot disagree by construction.
///
/// **What that costs is one rounding, and it is worth writing down.** The channel is eight
/// bits, so at [`InkScale::Double`] a mask value is recovered in steps of `2 ÷ 255` rather
/// than `1 ÷ 255`: at most one more level of 255 than the raster already rounds away, against
/// a departure the same clause puts at up to `(1 − α) · e` — half the mask's whole range at a
/// half-covered pixel over registration black. At [`InkScale::Unit`] the map is the identity
/// and this returns the `/TR` it was handed, so a `DeviceGray` group pays nothing at all.
fn derivation(scale: InkScale, transfer: Option<&Transfer>) -> Option<Transfer> {
    if scale == InkScale::Unit {
        return transfer.cloned();
    }
    let mut table = [0_u8; 256];
    for (index, entry) in table.iter_mut().enumerate() {
        #[expect(
            clippy::cast_precision_loss,
            reason = "index of a 256-entry table is exactly representable"
        )]
        let channel = index as f32 / 255.0;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 before the cast, and NaN clamps to the low bound"
        )]
        let derived = (scale.mask_value(channel) * 255.0)
            // not a repair: a mask value this reader computed, quantised to a byte, not a value the
            // file states.
            .clamp(0.0, 255.0)
            .round() as u8;
        *entry = transfer.map_or(derived, |transfer| transfer.apply(derived));
    }
    Some(Transfer::from_samples(table))
}

/// The four-component profile a mask group composites in: an `ICCBased` CMYK `/CS`, or the
/// intent's own where the `/CS` is `DeviceGray` read as that intent's black.
fn four_component_profile(space: Option<&ColourSpace>) -> Option<&Arc<crate::icc::Profile>> {
    match space? {
        ColourSpace::Icc { profile } if profile.channels() == 4 => Some(profile),
        black @ ColourSpace::Separation { alternate, .. } if black.is_grey_as_intent_black() => {
            four_component_profile(Some(alternate))
        }
        _ => None,
    }
}

/// How much ink a group blending in this space can weigh, or `None` if §11.5.3 sends it to
/// `DeviceGray` through RGB rather than through §10.4.2.3.
///
/// §11.6.5.1 makes the group's `/CS` "the colour space in which the compositing computation
/// is to be performed", and §11.5.3 converts the composited colour to luminosity afterwards.
/// This tree composites on the three components of the device raster, so the two agree only
/// where the space's luminosity is a function of that RGB — and §10.4.2 says exactly when
/// that is:
///
/// - **`DeviceRGB`** is the space §10.4.2.2's `gray = 0.3 R + 0.59 G + 0.11 B` is written
///   for, so compositing there and converting afterwards is the clause. `None`.
/// - **A CIE-based space** — `CalRGB`, `CalGray`, `Lab`, `ICCBased` — is composited in its
///   own components, which are no ink at all: `None`, and [`read`] answers it with the
///   space's own route where there is one — a component for one, three for three, a press
///   for four — weighed afterwards by §11.5.3's device branch under A23 (ADR 2552), as
///   [`luminosity_departure`] records.
/// - **A subtractive space** — `DeviceCMYK`, `DeviceGray`, and a `Separation`, `DeviceN` or
///   `Indexed` space resting on one — is the case this answers with a scale. §10.4.2.3
///   converts it to a grey level without going near RGB, so a group composited in the
///   device's three components is a different arithmetic and this tree's `DeviceCMYK` → RGB
///   table (ADR 0009) has no business standing in the way of a formula the clause prints in
///   full.
///
/// `DeviceGray` counts as subtractive here, which is worth the sentence: §10.4.2.3 calls a
/// grey level "the complement of the black component of CMYK", and a `k` operator inside a
/// `/DeviceGray` mask group is the same conversion one component narrower. It is also why
/// the two spaces get *different* scales rather than one: §11.6.6's `/CS` is "\[t]he colour
/// space into which colours shall be converted when painted into the group", and converting
/// into `DeviceGray` applies §10.4.2.3's `min` on the way in, so nothing in such a group can
/// weigh more than one unit. A `DeviceCMYK` group keeps four components until §11.5.3 and can
/// hold two. [`InkScale`] has the arithmetic.
///
/// A `Separation`, `DeviceN` or `Indexed` group colour space is one §11.6.6 excludes outright:
/// the restrictions there "exclude `Lab` and lightness-chromaticity `ICCBased` colour spaces,
/// as well as the special colour spaces `Pattern` , `Indexed` , `Separation` , and `DeviceN`",
/// so the recursion here is about a malformed file rather than a valid one, and it answers
/// with the scale of the space the file would have had to mean.
fn ink_scale(space: &ColourSpace) -> Option<InkScale> {
    match space {
        ColourSpace::Cmyk => Some(InkScale::Double),
        ColourSpace::Gray => Some(InkScale::Unit),
        ColourSpace::Separation { alternate, .. } => ink_scale(alternate),
        ColourSpace::Indexed { base, .. } => ink_scale(base),
        _ => None,
    }
}

/// Resolves Table 142's `/BC` into the components the group is composited onto.
///
/// §11.6.5.1 Table 142, of the entry:
///
/// > An array of component values specifying the colour that shall be used as the backdrop
/// > against which to composite the transparency group XObject G . This entry shall be
/// > consulted only if the subtype S is Luminosity . The array shall consist of n numbers,
/// > where n is the number of components in the colour space specified by the CS entry in
/// > the group attributes dictionary (see 11.6.6, "Transparency group XObjects" ). Default
/// > value: the colour space's initial value, representing black.
///
/// The count is what makes the group's `/CS` load-bearing here rather than decorative: the
/// same three numbers mean different colours in `DeviceRGB` and in a `Lab` space, and a
/// `/DeviceCMYK` backdrop is four.
///
/// Where `/BC` is absent the default is "the colour space's initial value, representing
/// black", and the colour space is the one `/CS` *states* — `stated`, the entry as the file
/// wrote it — rather than the space `space` resolved it to. A `/DeviceCMYK` group on a page
/// whose §14.11.5 output intent is a four-component profile is parsed as that profile, whose
/// own initial colour is no ink at all, the paper; the family's is §8.6.8's `[0.0 0.0 0.0
/// 1.0]`, and the intent describes the device the family's colours were prepared for rather
/// than replacing the family (ADR 1755). `ColourSpace::initial_colour_of` is that one
/// question, asked of no resource dictionary because a group attributes dictionary is not
/// drawn from one (ADR 1764).
fn backdrop_values(
    document: &Document,
    mask: &Dictionary,
    space: &ColourSpace,
    stated: &Object,
) -> Vec<f32> {
    document
        .get_key(mask, "BC")
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| document.resolve(item))
                // Each value's meaning is its place, so nothing is read past one that is no number.
                .map_while(|item| item.as_number())
                .map(|value| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "a colour component outside f32's range is not one"
                    )]
                    {
                        value as f32
                    }
                })
                .collect()
        })
        .filter(|values: &Vec<f32>| values.len() == space.components())
        // A `/BC` that is not n numbers is read as absent, logged by `table_142_faults` as
        // `SOFT_MASK_BACKDROP_UNUSABLE`.
        .unwrap_or_else(|| space.initial_colour_of(document, stated, &Dictionary::new()))
}

/// What a `/Luminosity` soft-mask dictionary states against Table 142, said beside the drawing
/// a reader still makes of it (ADR 3391).
///
/// Table 142's `/G`: "If the subtype S is Luminosity , the group attributes dictionary shall
/// contain a CS entry defining the colour space in which the compositing computation is to be
/// performed". A group without one, or with one that yields no space, is composited on device RGB,
/// which is a choice the file did not make.
///
/// Table 142's `/BC`: "The array shall consist of n numbers, where n is the number of components
/// in the colour space specified by the CS entry in the group attributes dictionary". One that is
/// not such an array is replaced by the space's initial colour ([`backdrop_values`]), which is the
/// absent entry's default and may not be the backdrop the producer meant.
fn table_142_faults(
    document: &Document,
    mask: &Dictionary,
    stated: &Object,
    space: Option<&ColourSpace>,
) -> Vec<String> {
    let mut faults = Vec::new();
    if stated.is_null() {
        faults.push(
            "a /Luminosity soft mask's group states no /CS, which Table 142's /G requires, so \
             it is composited on device RGB"
                .to_owned(),
        );
    }
    let entry = document.get_key(mask, "BC");
    if !stated.is_null() && space.is_none() {
        // Without a space there is no count of components to read `/BC` by, so it goes unread too.
        let backdrop = if entry.is_null() {
            ""
        } else {
            " and its /BC is not read"
        };
        faults.push(format!(
            "a /Luminosity soft mask's group states a /CS that gives no colour space, which Table \
             142's /G requires, so it is composited on device RGB{backdrop}"
        ));
    }
    if let Some(space) = space
        && !entry.is_null()
    {
        let numbers = entry.as_array().map(|items| {
            items
                .iter()
                .filter(|item| document.resolve(item).as_number().is_some())
                .count()
                == items.len()
                && items.len() == space.components()
        });
        if numbers != Some(true) {
            document.record_repair(
                &crate::repair::SOFT_MASK_BACKDROP_UNUSABLE,
                pdf_syntax::Site::WholeFile,
            );
            faults.push(format!(
                "a soft mask's /BC is not {} numbers, as Table 142 requires of its group's /CS, \
                 so the space's initial colour stands in for it",
                space.components()
            ));
        }
    }
    faults
}

/// The ink §10.4.2.3 weighs in Table 142's `/BC`.
///
/// A `/CS` this crate cannot parse leaves one whole unit, which is what every space's initial
/// value weighs and what §11.5.3's NOTE 2 calls the useful backdrop.
///
/// No alpha is taken from the conversion, and that is the clause rather than a simplification:
/// §11.5.3 composites the group onto "a fully opaque backdrop of a specified colour", so an
/// alpha a conversion happens to produce — a `/None` colourant's zero, say — is not this
/// colour's.
fn backdrop(
    document: &Document,
    mask: &Dictionary,
    space: Option<&ColourSpace>,
    stated: &Object,
) -> f32 {
    space.map_or(1.0, |space| {
        space.ink(&backdrop_values(document, mask, space, stated))
    })
}

/// What a mask group's report says about its `/CS`: [`luminosity_departure`]'s sentence, or the
/// poisoned table of presses said as itself rather than as a budget the page spent (ADR 2170).
fn mask_departures(
    space: Option<&ColourSpace>,
    own_components: bool,
    refused: Option<NoPress>,
) -> Vec<String> {
    if refused == Some(NoPress::Poisoned) {
        return vec![format!(
            "a soft mask's group states a CIE-based /CS and {}, so it is composited on \
             device RGB rather than in its own components and its luminosity is taken there",
            NoPress::Poisoned.why()
        )];
    }
    space
        .and_then(|space| luminosity_departure(space, own_components))
        .into_iter()
        .collect()
}

/// Names a mask group's `/CS` where the group was not composited in its own components.
///
/// §11.5.3 converts a mask group's composited colour to luminosity "in one of the following
/// ways, depending on the group's colour space", and there are two ways, chosen by whether the
/// space is CIE-based. **This tree takes the device branch for every space**, CIE-based or
/// not: the colorimetric branch — "\[f]or CIE-based spaces, convert to the CIE 1931 XYZ space
/// and use the Y component as the luminosity" — is what the clause asks, every other reader
/// weighs a CIE-based group's components as it would a device space's, and the owner chose
/// the readers' convention (A23, ADR 2552). The device branch reads:
///
/// > For device colour spaces, convert the colour to DeviceGray by implementation-defined
/// > means and use the resulting gray value as the luminosity, with no compensation for gamma
/// > or other colour calibration.
///
/// and it is carried out exactly, in the space the group names rather than in the device's
/// (ADR 0217):
///
/// - **`DeviceRGB`** is the space EXAMPLE 2's `Y = 0.30 R + 0.59 G + 0.11 B` is written for,
///   and `pdf_render::SoftMask::value` computes it on the rendered pixel.
/// - **`DeviceCMYK` and `DeviceGray`** send a colour to grey by §10.4.2.3 without passing
///   through RGB, so the group's elements are painted in the ink that clause weighs instead
///   of in colour — [`ink_scale`], and `crate::colour`'s `Compositing::Luminosity`. That
///   reaches an image's samples and a shading's ramp as well as an operator's colour, and the
///   `min` waits for the compositing the way §11.5.3 states (ADR 0220).
/// - **A CIE-based space** is composited in its own components, as §11.6.5.1 makes the `/CS`
///   "the colour space in which the compositing computation is to be performed", and those
///   components are then weighed as the device family of the same count would be: one
///   component is the grey itself (`Compositing::Calibrated`, ADR 0796's route), three take
///   EXAMPLE 2's `DeviceRGB` weights (`Compositing::Additive`,
///   `pdf_render::Luminance::device_rgb`), and four its `DeviceCMYK` formula
///   (`Compositing::Subtractive`, §11.4.7's pair of rasters read by
///   `pdf_render::Luminance::device_ink`, ADR 0857's route).
///
/// What is left, and named here, is three shapes the group could not be composited in its own
/// components for, and the condition is the compositing chosen rather than a list of space
/// names for the reason trap 11 gives — a space that gains a route stops being reported by
/// construction:
///
/// - **A `Lab` group.** §11.3.4 rules the space out of a blending space outright, so there is
///   no compositing in it to carry out.
/// - **A four-component CIE-based group this interpretation has no press for**: a file whose
///   page has already spent the memory it may keep for presses on other spaces, or a profile
///   that yields no press at all. Both are the budget or the file rather than the clause, and
///   both are named.
/// - **A CIE-based group this tree has no route into**: a profile that states no "from CIE"
///   half, which §11.3.4 requires of a blending space — "the ICC profile shall be capable of
///   both device to PCS and PCS to device transformations" — or a one-component curve with no
///   inverse. Without a conversion in there is nothing to composite in the space.
///
/// Each is composited on the device's three components and weighed there with EXAMPLE 2's
/// `DeviceRGB` weights, and the report says so rather than leaving it to be discovered.
fn luminosity_departure(space: &ColourSpace, own_components: bool) -> Option<String> {
    if own_components {
        return None;
    }
    match space {
        ColourSpace::Lab { .. } => Some(
            "a soft mask's group is composited in device RGB and its luminosity taken there, \
             rather than in the blending colour space its /CS names: §11.3.4 forbids Lab as a \
             blending colour space, so §11.5.3 has no CIE-based route to take for it"
                .to_owned(),
        ),
        ColourSpace::Icc { profile } if profile.channels() == 4 => Some(
            "a soft mask's group states a four-component ICCBased /CS this reader has no \
             press for — §11.3.4 requires a blending space's profile to be \"capable of both \
             device to PCS and PCS to device transformations\", and a page may name only so \
             many distinct presses — so it is composited on device RGB rather than in its own \
             four components and its luminosity is taken there"
                .to_owned(),
        ),
        ColourSpace::CalGray { .. } | ColourSpace::CalRgb { .. } | ColourSpace::Icc { .. } => Some(
            "a soft mask's group states a CIE-based /CS this reader has no route into — \
                 §11.3.4 requires a blending space's profile to be \"capable of both device to \
                 PCS and PCS to device transformations\", and a curve with no inverse is not — \
                 so it is composited on device RGB rather than in its own components and its \
                 luminosity is taken there"
                .to_owned(),
        ),
        _ => None,
    }
}

/// Samples Table 142's `/TR` onto the 256 values an eight-bit mask value can take.
///
/// This is the document's function alone; [`derivation`] is what composes it with the rest of
/// §11.5.3's arithmetic for a group painted in a scaled channel.
///
/// `Ok(None)` is the identity, which is both the default and what the name `/Identity`
/// selects. An unreadable function is an error rather than a silently identity one: a
/// transfer function is how a producer inverts or shapes a mask, and ignoring it draws the
/// mask the file did not ask for.
fn transfer(document: &Document, mask: &Dictionary) -> Result<Option<Transfer>, String> {
    let entry = document.get_key(mask, "TR");
    match &entry {
        Object::Null => return Ok(None),
        Object::Name(name) if name.as_bytes() == b"Identity" => return Ok(None),
        _ => {}
    }
    let function = Function::parse(document, &entry)
        .map_err(|error| format!("/SMask has a /TR and {error}"))?;

    let mut table = [0_u8; 256];
    for (index, entry) in table.iter_mut().enumerate() {
        #[expect(
            clippy::cast_precision_loss,
            reason = "index of a 256-entry table is exactly representable"
        )]
        let input = index as f32 / 255.0;
        let outputs = function.eval(&[input]);
        let Some(value) = outputs.first() else {
            return Err("/SMask has a /TR returning no value".to_owned());
        };
        // §11.6.5.1: "The computed output shall be in the range 0.0 to 1.0; if it falls
        // outside this range, it shall be forced to the nearest valid value."
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 before the cast, and NaN clamps to the low bound"
        )]
        {
            // not a repair: a mask value this reader computed, quantised to a byte, not a value the
            // file states.
            *entry = (value * 255.0).clamp(0.0, 255.0).round() as u8;
        }
    }
    // ISO 32000-2 §7.10.5.3's errors that depend on the input are met while sampling; a table
    // built from the evaluator's stand-ins is a mask the file did not describe.
    if let Some(fault) = function.evaluation_fault() {
        return Err(format!("/SMask has a /TR and {fault}"));
    }
    Ok(Some(Transfer::from_samples(table)))
}

/// Names an object's kind for a report.
fn type_of(object: &Object) -> &'static str {
    match object {
        Object::Null => "absent",
        Object::Boolean(_) => "a boolean",
        Object::Integer(_) | Object::Real(_) => "a number",
        Object::String(_) => "a string",
        Object::Name(_) => "a name",
        Object::Array(_) => "an array",
        Object::Dictionary(_) => "a dictionary",
        Object::Stream(_) => "a stream",
        Object::Reference(_) => "an unresolved reference",
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::sync::Arc;

    use pdf_render::{Rasterizer, TargetSpec};
    use pdf_syntax::{Document, Object, ObjectId};
    use render_cpu::CpuRasterizer;

    use super::{SoftMaskEntry, entry_with_output_intent};
    use crate::colour::{ColourSpace, Compositing, GreyReading, InkScale, Plane, Presses};

    /// A document whose object 5 is a `/Luminosity` mask group stating `/CS /DeviceCMYK`, and
    /// whose object 6 is the `gs` dictionary naming it.
    fn document_with_a_cmyk_mask_group() -> Document {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] >>".to_owned(),
            "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] \
             /Group << /S /Transparency /CS /DeviceCMYK >> /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
            "<< /SMask << /S /Luminosity /G 5 0 R >> >>".to_owned(),
        ];
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = writeln!(out, "xref\n0 {size}");
        out.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
    }

    /// A two-way CMYK profile assembled byte by byte, for the test below alone.
    ///
    /// `crate::icc::fixtures` builds the same profile for the ICC parser's own tests, but it is a
    /// `#[cfg(test)]` item and `icc` is moving behind a crate boundary (ADR 1131): a dependent
    /// crate cannot see `#[cfg(test)]` code, so a soft-mask test that reaches across for it would
    /// not compile once the move lands. The profile is re-derived here instead — the same answer
    /// `crate::content`'s integration tests already give in `tests/transparency_groups.rs`, which
    /// crossed this boundary first as an external crate. What the profile has to be is a parseable
    /// CMYK profile carrying both an `A2B1` ("to CIE") and a `B2A1` ("from CIE") table, so that
    /// `Press::luminance` answers; the corner values are not asserted on here.
    mod cmyk {
        #![expect(
            clippy::arithmetic_side_effects,
            reason = "layout arithmetic on a fixture's own constants, which cannot overflow"
        )]

        /// D50, the white point ICC.1 gives its connection space.
        const WHITE: [f32; 3] = [0.964_2, 1.0, 0.824_9];

        /// A 128-byte header, the tag count, one 12-byte entry per tag, then the tags themselves.
        fn profile_of(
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

        /// An `mft2` tag with two grid points per axis and identity curves.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the fixture's constants are written as the fixed-point values it encodes"
        )]
        fn mft2_tag(inputs: usize, outputs: usize, clut: &[u16]) -> Vec<u8> {
            let mut tag = Vec::new();
            tag.extend_from_slice(b"mft2");
            tag.extend_from_slice(&[0; 4]);
            tag.push(u8::try_from(inputs).expect("small"));
            tag.push(u8::try_from(outputs).expect("small"));
            tag.push(2);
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
                (1 << inputs) * outputs,
                "a corner per grid point"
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

        /// A "to CIE" table of a press whose black ink alone darkens: `XYZ = D50 × (1 − 0.9 k)`.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the fixture's constants are written as the fixed-point values it encodes"
        )]
        fn black_only_clut() -> Vec<u16> {
            let mut clut = Vec::with_capacity(48);
            for corner in 0..16usize {
                let black = if corner & 1 == 1 { 1.0f32 } else { 0.0 };
                for white in WHITE {
                    clut.push((white * (1.0 - 0.9 * black) * 32768.0) as u16);
                }
            }
            clut
        }

        /// A "from CIE" table whose corners state one minus each chromatic input and no black.
        fn complement_clut() -> Vec<u16> {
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

        /// A v2 CMYK profile over an XYZ connection space carrying both directions.
        pub(super) fn two_way_cmyk_profile() -> Vec<u8> {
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
    }

    /// A `/Luminosity` group's `/DeviceCMYK` is the output intent's press where the page has
    /// one, and the assumed press's ink where it has none.
    ///
    /// §11.6.6 makes the group's `/CS` "[t]he colour space into which colours shall be
    /// converted when painted into the group", and §14.11.5's intent says what a device space
    /// means on the page, so the two together put the group in the intent's press — the same
    /// answer `crate::content::transparency::page_press` gives the page's own group. This is
    /// the unit-level half of that claim: the interpreter-level half waits on
    /// `crate::content::ext_gstate` handing its intent to [`entry_with_output_intent`], which is
    /// the one call site (ADR 1008).
    #[test]
    fn a_luminosity_groups_device_cmyk_is_the_output_intents_press() {
        let document = document_with_a_cmyk_mask_group();
        let Object::Dictionary(gs) = document.get(ObjectId::new(6, 0)) else {
            panic!("object 6 is the graphics state parameter dictionary");
        };
        // Both directions, because a press composites *into* its profile: `Press::luminance`
        // answers only for a profile with a "from CIE" table, which §8.6.5.5 requires of a
        // blending space, and a one-way intent leaves the group on the device route with the
        // departure reported.
        let profile = crate::icc::Profile::parse(&cmyk::two_way_cmyk_profile())
            .expect("the fixture profile parses");
        let identity = profile.identity();
        let intent = ColourSpace::Icc {
            profile: Arc::new(profile),
        };
        let presses = Presses::within(usize::MAX);

        let SoftMaskEntry::Mask(under_intent) = entry_with_output_intent(
            &document,
            &gs,
            (&presses, &pdf_syntax::Dictionary::new()),
            (Some(&intent), GreyReading::Device),
        ) else {
            panic!("the mask is usable");
        };
        match &under_intent.compositing {
            Compositing::Subtractive(Plane::Chromatic, press, _) => assert!(
                press.is_of_profile(identity),
                "the group composites in the intent's own press"
            ),
            other => panic!("the group's /DeviceCMYK should be the intent's press, not {other:?}"),
        }
        assert!(
            under_intent.luminance.is_some() && under_intent.black_backdrop.is_some(),
            "and §11.5.3's Y is the press's grid over four components, with the black half's \
             backdrop beside it"
        );

        let SoftMaskEntry::Mask(without) = entry_with_output_intent(
            &document,
            &gs,
            (&presses, &pdf_syntax::Dictionary::new()),
            (None, GreyReading::Device),
        ) else {
            panic!("the mask is usable");
        };
        assert!(
            matches!(
                without.compositing,
                Compositing::Luminosity(InkScale::Double)
            ),
            "with no intent the same group is §10.4.2.3's ink at the assumed press's scale, \
             not {:?}",
            without.compositing
        );
    }

    /// A page painting black through a `/Luminosity` mask whose `/DeviceCMYK` group draws
    /// nothing, on a page whose output intent is [`cmyk::two_way_cmyk_profile`] — so every
    /// pixel of the mask is §11.5.3's luminosity of Table 142's backdrop alone. `backdrop` is
    /// the mask dictionary's `/BC` entry, or nothing.
    fn black_through_an_empty_cmyk_mask(backdrop: &str) -> Vec<u8> {
        let mut hex = String::new();
        for byte in cmyk::two_way_cmyk_profile() {
            let _ = write!(hex, "{byte:02X}");
        }
        let content = "/GS gs 0 g 0 0 20 20 re f";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
             /OutputConditionIdentifier (fixture) /DestOutputProfile 6 0 R >>] >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R \
             /Resources << /ExtGState << /GS << /SMask << /S /Luminosity /G 5 0 R {backdrop} >> \
             >> >> >> >>"
                .replace("{backdrop}", backdrop),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] \
             /Group << /S /Transparency /CS /DeviceCMYK >> /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
            format!(
                "<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
                hex.len().saturating_add(1)
            ),
        ];
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = writeln!(out, "xref\n0 {size}");
        out.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        let document = Document::open(out.into_bytes()).expect("the fixture is a valid PDF");
        let page = crate::Pages::new(&document).get(0).expect("page one");
        let interpretation = crate::interpret(&document, &page);
        assert!(
            interpretation.is_complete(),
            "the fixture draws completely: {:?}",
            interpretation.unsupported
        );
        let list = interpretation.display_list;
        let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("a valid target");
        CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported")
            .data
            .clone()
    }

    /// Table 142's `/BC` defaults to the *family's* initial colour where an output intent stands
    /// in for the group's `/DeviceCMYK`: "the colour space's initial value, representing black".
    ///
    /// §8.6.8 starts `DeviceCMYK` at `[0.0 0.0 0.0 1.0]`; the intent's profile, as a space of its
    /// own, starts at no ink. The group's four components are weighed by EXAMPLE 2's formula for
    /// four inks, §11.5.3's device branch (A23, ADR 2552), so the family's black is
    /// `1 − min(1, 1)`, zero, and the mask lets none of the black through — the white page's 255
    /// — where the profile's zeros are the paper's 1 and let all of it through, 0. The default
    /// must draw what `/BC [0 0 0 1]` draws (ADR 1764).
    #[test]
    fn a_cmyk_mask_groups_default_backdrop_is_the_familys_black_under_an_intent() {
        let level = |raster: &[u8]| raster[(10 * 20 + 10) * 4];
        let defaulted = level(&black_through_an_empty_cmyk_mask(""));
        let stated_black = level(&black_through_an_empty_cmyk_mask("/BC [0 0 0 1]"));
        let stated_paper = level(&black_through_an_empty_cmyk_mask("/BC [0 0 0 0]"));
        assert_eq!(
            defaulted, stated_black,
            "the default backdrop is the family's initial colour"
        );
        assert_eq!(
            defaulted, 255,
            "none of the black comes through the family's black backdrop"
        );
        assert!(
            stated_paper.abs_diff(defaulted) > 1,
            "and the paper's backdrop, {stated_paper}, is more than a level away from it"
        );
    }
}
