//! `JPXDecode` (ISO 32000-2 §7.4.9), decoded by the sandboxed worker.
//!
//! The image dictionary's `/ColorSpace` is optional here and, where absent, the codestream's own
//! colour specification governs; `/BitsPerComponent` is ignored either way, and `/Decode` follows
//! `/ColorSpace`'s absence rather than the filter (ADR 0468).

use std::sync::Arc;

use pdf_sandbox::{Decoded, Request};
use pdf_syntax::{Dictionary, Document, ImageStream, Object, Site, Stream};

use crate::colour::{Conversion, ExtendedEncoding, ExtendedSrgb};
use crate::refusal::{Fallback, Refusal, Refused, Told};

use super::combine::alpha_on_grid;
use super::convert::channel;
use super::device_scale::SoftMaskAtDeviceScale;
use super::dispatch::{SamplesOnGrid, positive_integer};
use super::space::{ColourSpace, Decode, Dictionaries, space_name};
use super::unpack::{Painting, Prematte, Samples, pack_bits, unpack};
use super::{Detail, ImageError};

/// Processor instructions a decode takes for each sample of each component, and for each byte of the
/// codestream: least squares over codestreams of the pdf.js corpus from a tenth of a megapixel up,
/// each decoded under `perf stat -e instructions:u` (`pdf-sandbox`'s `jpx_level_cost`). The sum is
/// within 27 % of every one of them (ADR 10664).
const INSTRUCTIONS_PER_SAMPLE: u64 = 107;
/// See [`INSTRUCTIONS_PER_SAMPLE`].
const INSTRUCTIONS_PER_BYTE: u64 = 1204;

/// What a tenth of a second of decoding is, in instructions: under it a picture is not worth
/// showing twice (`doc/questions/A2842`). ADR 10297's 3 210 million took 0.8 seconds.
const WORTH_A_FIRST_LOOK: u64 = 400_000_000;

/// `data` decoded, and whether to a coarser level than the picture's own: the first look a reading
/// asked for, where the picture's samples are amounts, which a stencil's, a colour key's and an
/// `Indexed` space's are not.
fn decoded(data: &[u8], indices: bool, painting: Painting) -> Result<(Decoded, bool), ImageError> {
    let amounts = !indices && !painting.is_mask && painting.colour_key.is_none();
    if painting.detail == Detail::FirstLook
        && amounts
        && let Some(coarse) = first_look(data)
    {
        return Ok((coarse, true));
    }
    let whole = pdf_sandbox::decode(&Request::Jpx { data, indices }).map_err(ImageError::from)?;
    Ok((whole, false))
}

/// `data` decoded one resolution level coarser, where its own decode is slow enough to be worth a
/// first look; `None` where it is quick, and where it has no such level or that level does not
/// decode, in which cases the caller decodes the picture itself and answers what that does.
///
/// **How slow it is is told from the codestream's size and its `SIZ` marker, never from a clock**, so
/// which picture a page first shows is a function of the bytes.
fn first_look(data: &[u8]) -> Option<Decoded> {
    // not a repair: the picture's own decode follows wherever there is no first look.
    let codestream = crate::jpeg2000::Headers::parse(data).ok()?.codestream?;
    let side = |grid: u32, offset: u32| u64::from(grid.saturating_sub(offset));
    let samples = side(codestream.grid_width, codestream.x_offset)
        .saturating_mul(side(codestream.grid_height, codestream.y_offset))
        .saturating_mul(codestream.depths.len() as u64);
    let instructions = samples
        .saturating_mul(INSTRUCTIONS_PER_SAMPLE)
        .saturating_add((data.len() as u64).saturating_mul(INSTRUCTIONS_PER_BYTE));
    if instructions < WORTH_A_FIRST_LOOK {
        return None;
    }
    // not a repair: §7.4.9 NOTE 3 lets a reader choose a lower resolution, and the whole decode answers
    // for a codestream that has none.
    pdf_sandbox::decode(&Request::JpxCoarser { data }).ok()
}

/// Decodes a JPEG 2000 image through the sandbox.
///
/// ISO 32000-2 §7.4.9. Returns the samples, the grid they are on, and whether an opacity
/// channel came with them, which decides whether an `/SMask` may still be applied.
///
/// The grid is the codec's answer rather than the dictionary's, because a codestream over
/// the confined worker's budget comes back at one of its own reduced resolution levels
/// (§7.4.9 NOTE 3) — `issue19517.pdf`'s 12608×16806 scan decodes at 3152×4202. The
/// dictionary's `/Width` and `/Height` are still checked, against the grid the codestream
/// *states*, which the worker reports beside the raster for exactly that purpose.
pub(super) fn decode_jpx(
    at: Dictionaries,
    source: &ImageStream,
    (width, height): (u32, u32),
    painting: Painting,
) -> Result<SamplesOnGrid, ImageError> {
    let Dictionaries {
        document,
        dict,
        resources,
    } = at;
    // Resolved before the request: §7.4.9 gives `/ColorSpace` precedence over every colour
    // specification in the JPEG 2000 data, a palette included, so it decides what is decoded.
    let declared = document.get_key(dict, "ColorSpace");
    let declared_space = if matches!(declared, Object::Null) {
        None
    } else {
        // Under the page's output intent, as [`colour_space`] parses every other image's:
        // the codestream's colour specification is what §7.4.9 lets `/ColorSpace` override,
        // and a `/DeviceCMYK` stated here means what it means on this page.
        Some(
            painting
                .into
                .parse_space(document, &declared, resources)
                .ok_or_else(|| ImageError::UnsupportedColourSpace {
                    space: space_name(&declared),
                })?,
        )
    };
    let indices = matches!(
        declared_space,
        Some(crate::colour::ColourSpace::Indexed { .. })
    );

    let choice = jpx_colour_choice(&source.data, declared_space.is_some(), Sycc::ByAnnexC);
    let (decoded, coarse) = decoded(&choice.data, indices, painting)?;
    let Decoded::Raster(mut raster) = decoded else {
        return Err(ImageError::Malformed {
            detail: "JPEG 2000 did not decode to component samples".to_owned(),
        });
    };
    premultiplied_opacity_channel(&mut raster, &source.data);

    // §7.4.9: "Width and Height shall match the corresponding width and height values in
    // the JPEG 2000 data." The values *in the data* are what the codestream states, which
    // the worker reports beside the raster — a decode at a reduced resolution level changes
    // the raster without changing the data's statement, and comparing against the raster
    // would fail exactly the files the reduction exists to draw.
    if (raster.stated_width, raster.stated_height) != (width, height) {
        return Err(ImageError::Malformed {
            detail: format!(
                "JPEG 2000 data states {}x{} but the dictionary says {width}x{height}",
                raster.stated_width, raster.stated_height
            ),
        });
    }

    // §8.9.5.1 Table 87, `/SMaskInData`: code 1 and 2 both mean the samples carry opacity,
    // and 2 additionally means the colour components were multiplied by it. Absent or 0
    // means ignore any that is there.
    let smask_in_data = smask_in_data(document, dict);
    let opacity_channel = JpxOpacity {
        use_opacity: smask_in_data != 0 && raster.has_opacity,
        premultiplied: smask_in_data == 2,
    };

    if painting.is_mask {
        return jpx_stencil(document, dict, &raster, painting.fill, opacity_channel);
    }

    let told = tell_of_the_profiles(document, &choice.met);
    let stated_by_the_dictionary = declared_space.is_some();
    let extended = extended_on(choice.extended, &raster);
    let space = match (declared_space.or(choice.space), extended) {
        (Some(space), _) => space,
        (None, Some(_)) => ExtendedSrgb::connection_space(),
        (None, None) => codestream_colour_space(&raster)?,
    };

    read_the_supposed_opacity_channel(
        &mut raster,
        &space,
        stated_by_the_dictionary && smask_in_data == 0,
    )?;

    let reading = match extended {
        Some(extended) => JpxReading::Extended(extended),
        None => JpxReading::Mapped(jpx_decode(
            document,
            dict,
            &space,
            stated_by_the_dictionary,
            u32::from(raster.precision),
        )),
    };
    let KeyedSamples {
        ranges: colour_key,
        shortfall,
    } = colour_key_in_the_rasters_domain(painting.colour_key, &raster);
    // §11.6.5.2's inversion pairs the mask's samples with the parent's by position, and
    // Table 143 makes the two grids the dictionary's. A codestream decoded at one of its reduced
    // levels is on another, and the mask is carried onto it over the same footprints
    // ([`alpha_on_grid`], ADR 1324), so the pre-blending is undone there too.
    let grid = (raster.width, raster.height);
    let carried = matte_alpha_on(painting.matte, (width, height), grid);
    let on_grid = (painting.matte.zip(carried.as_deref())).map(|(m, alpha)| m.carried(alpha));
    Ok(SamplesOnGrid {
        samples: jpx_samples_to_rgba(
            &raster,
            &space,
            &reading,
            opacity_channel,
            colour_key,
            painting.into,
            on_grid.as_ref().or(painting.matte),
        ),
        grid,
        opacity_included: opacity_channel.use_opacity,
        stencil_opacity: None,
        shortfall,
        mask_in_alpha: false,
        layout: pdf_render::SampleLayout::Rgba,
        window: None,
        told,
        coarse,
    })
}

/// A `JPXDecode` image's samples as the confined decoder delivered them, before any colour is
/// made of them: what a writer that must carry the image re-encodes (ADR 1333).
///
/// [`decode`] turns these into an eight-bit RGBA raster for a page; a writer that clears part of
/// the image and keeps the rest (§12.5.6.23's redaction) needs the step before that, because
/// every sample outside the part it clears is to be carried as the file had it. So this stops
/// where [`decode`]'s own JPEG 2000 route starts to convert: the components at the precision
/// Table 87 leaves to the processor — "\[t]he bit depth is determined by the PDF processor in the
/// process of decoding the JPEG 2000 image" — the colour space §7.4.9's precedence names, the
/// `/Decode` pairs a reader maps the samples through, and `/SMaskInData`'s opacity channel apart.
///
/// [`decode`]: super::decode
#[derive(Debug, Clone)]
pub struct JpxSamples {
    /// Columns of the raster, which [`jpx_samples`] has held to the dictionary's `/Width`.
    pub width: u32,
    /// Rows of the raster, held to the dictionary's `/Height`.
    pub height: u32,
    /// Colour components per pixel.
    pub components: usize,
    /// Bits per sample of the widest channel, 1 to [`pdf_sandbox::MAX_PRECISION`], which sizes
    /// every sample's field as [`pdf_sandbox::Raster::field_bytes`] says: one byte to eight, two
    /// big-endian bytes to sixteen, three above (ADR 2470).
    pub precision: u8,
    /// Each colour component's own depth, which its integers are at within that field — all
    /// [`Self::precision`] unless §7.4.9's "\[t]he colour components in an image may have
    /// different numbers of bits per sample" applies (ADR 1371).
    pub depths: Vec<u8>,
    /// The opacity channel's own depth, where [`Self::opacity`] is carried.
    pub opacity_depth: u8,
    /// The colour components, interleaved, each at its own depth in [`Self::precision`]'s
    /// field.
    pub colour: Vec<u8>,
    /// Table 87's opacity channel at [`Self::precision`], where `/SMaskInData` is 1 or 2 and the
    /// codestream carries one; `None` where a reader applies none.
    pub opacity: Option<Vec<u8>>,
    /// Whether the colour components were multiplied by that opacity (`/SMaskInData` 2).
    pub premultiplied: bool,
    /// Which colour space the components are in.
    pub space: JpxSpace,
    /// The §8.9.5.2 `/Decode` pair a reader maps each component through at [`Self::precision`]:
    /// the dictionary's where it states a colour space and a pair, Table 88's default otherwise.
    pub decode: Vec<(f32, f32)>,
}

/// The samples a caller of [`jpx_samples`] that states no budget of its own asks for: the most
/// the ordinary confined worker decodes a codestream to at full resolution.
pub const ORDINARY_JPX_SAMPLES: u64 = pdf_sandbox::ORDINARY_SAMPLES;

/// The colour space a `JPXDecode` image's samples are in, by §7.4.9's precedence.
#[derive(Debug, Clone, PartialEq)]
pub enum JpxSpace {
    /// The image dictionary states one, and "any colour space specifications in the JPEG 2000
    /// data shall be ignored" — so the dictionary's entry describes the samples as it stands.
    Stated,
    /// The codestream's, one component.
    Gray,
    /// The codestream's, three components.
    Rgb,
    /// The codestream's, four components.
    Cmyk,
    /// The codestream's own ICC profile, which this crate can read.
    Icc(Vec<u8>),
    /// The codestream's enumerated CIE Lab, T.801 M.11.7.4.1, whose samples are §8.6.5.4's `Lab`
    /// over a `Range` of `[-128 127 -128 127]` under the white point of the illuminant its `IL`
    /// field names (ADRs 1383, 1713).
    Lab {
        /// That white point, as CIE 1931 XYZ: [`crate::jpeg2000::Illuminant::white_point`].
        white: [f32; 3],
    },
}

/// Decodes a `JPXDecode` image's samples through the confined decoder without converting them.
///
/// The steps are [`decode`]'s own up to the colour: §7.4.9's grid check against the data's
/// statement, the same reading of an opacity channel, and the same fallback where the
/// codestream's colour specification cannot be used. What differs is the request: [`decode`]
/// lets a codestream over the decoder's budget come back at a reduced resolution level, which
/// §7.4.9 NOTE 3 permits a viewer, and a raster on that grid is not the image's own. So this
/// asks for the full resolution within `samples` — pixels times channels — and a codestream
/// larger than that is refused by the decoder rather than reduced
/// (`pdf_sandbox::Request::JpxWhole`, ADR 1333).
///
/// # Errors
///
/// See [`ImageError`].
///
/// [`decode`]: super::decode
pub fn jpx_samples(
    document: &Document,
    dict: &Dictionary,
    resources: &Dictionary,
    (data, samples): (&[u8], u64),
) -> Result<JpxSamples, ImageError> {
    let width = positive_integer(document, dict, "Width")?;
    let height = positive_integer(document, dict, "Height")?;
    let declared = document.get_key(dict, "ColorSpace");
    let declared_space = if matches!(declared, Object::Null) {
        None
    } else {
        Some(
            crate::colour::ColourSpace::parse(document, &declared, resources).ok_or_else(|| {
                ImageError::UnsupportedColourSpace {
                    space: space_name(&declared),
                }
            })?,
        )
    };
    let indices = matches!(
        declared_space,
        Some(crate::colour::ColourSpace::Indexed { .. })
    );
    let decoded = |choice: &JpxColourChoice<'_>| {
        writer_raster(&choice.data, (indices, samples), (width, height))
    };
    let mut choice = jpx_colour_choice(data, declared_space.is_some(), Sycc::ByAnnexC);
    let mut raster = decoded(&choice)?;
    let smask_in_data = smask_in_data(document, dict);
    let stated = declared_space.is_some();
    // A writer carries these samples under a §8.6 colour space, and PIMA 7667's encodings are
    // none of them: equation 5's offset and the odd extension of equations 6a to 6c put
    // components outside every range a `/Decode` pair into `CalRGB`, `Lab` or an ICC profile's
    // curves can carry. Writing them as the device space of their channel count would recolour
    // an image this crate draws as its codestream states, so the samples are refused by name
    // (ADR 2292).
    //
    // sYCC is the one of them whose every colour inside sRGB's gamut is an sRGB colour: PIMA
    // 7667's Annex C says of its C.2 that "there will be an exact correspondence between the sRGB
    // image data and the e-sRGB image data", and the codec's matrix agrees with C.2 to a level
    // there (ADR 2794). So an sYCC image all of whose pixels lie inside the gamut is handed on as
    // the codec's RGB, as it was before C.2 drew it, and only one with a colour outside it is
    // refused, since that colour is the one a `DeviceRGB` sample would clip (ADR 2863).
    if let Some(extended) = extended_on(choice.extended, &raster) {
        if !(extended.encoding() == ExtendedEncoding::SrgbYcc
            && every_pixel_within_srgb(&raster, extended))
        {
            return Err(refused_for_a_writer(extended));
        }
        choice = jpx_colour_choice(data, declared_space.is_some(), Sycc::ByTheCodec);
        raster = decoded(&choice)?;
    }
    let space = match declared_space.or(choice.space) {
        Some(space) => space,
        None => codestream_colour_space(&raster)?,
    };
    read_the_supposed_opacity_channel(&mut raster, &space, stated && smask_in_data == 0)?;
    let jpx_space = if stated {
        JpxSpace::Stated
    } else {
        match (&space, &raster.colour) {
            (crate::colour::ColourSpace::Lab { white, .. }, _) => JpxSpace::Lab { white: *white },
            (crate::colour::ColourSpace::Icc { .. }, pdf_sandbox::Colour::Icc(profile)) => {
                JpxSpace::Icc(profile.clone())
            }
            (crate::colour::ColourSpace::Rgb, _) => JpxSpace::Rgb,
            (crate::colour::ColourSpace::Cmyk, _) => JpxSpace::Cmyk,
            _ => JpxSpace::Gray,
        }
    };
    let components = usize::from(raster.components);
    let decode = jpx_decode_pairs(
        document,
        stated.then_some(dict),
        &space,
        (components, u32::from(raster.precision)),
    );
    let opacity = smask_in_data != 0 && raster.has_opacity;
    let (colour, opacity_channel) = split_opacity(&raster, raster.has_opacity);
    Ok(JpxSamples {
        width: raster.width,
        height: raster.height,
        components,
        precision: raster.precision,
        depths: (0..components)
            .map(|channel| raster.depth_of(channel))
            .collect(),
        opacity_depth: raster.depth_of(components),
        colour,
        opacity: opacity.then_some(opacity_channel).flatten(),
        premultiplied: opacity && smask_in_data == 2,
        space: jpx_space,
        decode,
    })
}

/// The §8.9.5.2 pair a reader maps each of a `JPXDecode` image's components through: the
/// dictionary's `/Decode` where `dict` is given — the dictionary states the colour space, so
/// its entries describe the samples — and Table 88's default for `space` otherwise.
fn jpx_decode_pairs(
    document: &Document,
    dict: Option<&Dictionary>,
    space: &crate::colour::ColourSpace,
    (components, precision): (usize, u32),
) -> Vec<(f32, f32)> {
    let pairs: Vec<f32> = dict
        .and_then(|dict| {
            document
                .get_key(dict, "Decode")
                .as_array()
                .map(<[Object]>::to_vec)
        })
        .map_or_default(|items| {
            items
                .iter()
                // Each value's meaning is its place, so nothing is read past one that is no number.
                .map_while(|item| document.resolve(item).as_number())
                .map(|value| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "a component value beyond f32 is clamped to its permitted \
                                  range by every reader either way"
                    )]
                    {
                        value as f32
                    }
                })
                .collect()
        });
    (0..components)
        .map(|component| {
            let at = component.saturating_mul(2);
            match (pairs.get(at), pairs.get(at.saturating_add(1))) {
                (Some(low), Some(high)) => (*low, *high),
                _ => space.default_decode(component, precision),
            }
        })
        .collect()
}

/// A raster's colour components and, where `has_opacity`, its last channel apart.
/// Table 87's `/SMaskInData`.
///
/// The entry is optional, and a document stating none asks nothing of the codestream's own
/// opacity, which code 0 says "shall be ignored". An integer is read as stated: §11.6.4.3 makes
/// the embedded soft mask govern where the entry "is present with a value other than 0", so an
/// integer the table does not list still asks for it, and only code 2 says the colour was
/// premultiplied. A value that is no integer is read as 0, and logged as
/// `SOFT_MASK_IN_DATA_UNUSABLE`.
fn smask_in_data(document: &Document, dict: &Dictionary) -> i64 {
    let stated = document.get_key(dict, "SMaskInData");
    match document.read_as_integer(stated, Site::WholeFile) {
        Object::Null => 0,
        Object::Integer(code) => code,
        _ => {
            smask_in_data_unusable(document);
            0
        }
    }
}

/// Logs an `/SMaskInData` read past. The decoder is handed the image's dictionary and not its
/// object, so the repair is placed at the file.
#[cold]
fn smask_in_data_unusable(document: &Document) {
    document.record_repair(&crate::repair::SOFT_MASK_IN_DATA_UNUSABLE, Site::WholeFile);
}

fn split_opacity(raster: &pdf_sandbox::Raster, has_opacity: bool) -> (Vec<u8>, Option<Vec<u8>>) {
    if !has_opacity {
        return (raster.data.clone(), None);
    }
    let width = pdf_sandbox::Raster::field_bytes(raster.precision);
    let colour_bytes = usize::from(raster.components).saturating_mul(width);
    let pixel_bytes = colour_bytes.saturating_add(width);
    let mut colour = Vec::with_capacity(raster.data.len());
    // not a repair: an arithmetic guard on this reader's own buffer size, not a value the file
    // states.
    let mut opacity = Vec::with_capacity(raster.data.len().checked_div(pixel_bytes).unwrap_or(0));
    for pixel in raster.data.chunks_exact(pixel_bytes) {
        let (components, alpha) = pixel.split_at(colour_bytes);
        colour.extend_from_slice(components);
        opacity.extend_from_slice(alpha);
    }
    (colour, Some(opacity))
}

/// A `/Matte`'d mask's samples on the grid a `JPXDecode` parent decoded to, where that is not the
/// stated one — §7.4.9 NOTE 3's reduced level — or `None` where no carrying is needed.
fn matte_alpha_on(
    matte: Option<&Prematte>,
    stated: (u32, u32),
    grid: (u32, u32),
) -> Option<Vec<u8>> {
    matte
        .filter(|_| grid != stated)
        .map(|matte| alpha_on_grid(matte.alpha, stated, grid))
}

/// Takes the channel a JP2 file's `cdef` box states as premultiplied opacity for the raster's
/// opacity channel, where the decoder counted it as colour.
///
/// ISO/IEC 15444-1 I.5.3.6 Table I-16 gives a channel three kinds: 0 colour, 1 opacity, and 2
/// premultiplied opacity. All but the first are opacity, and §7.4.9 reads the data's opacity
/// channel with Table 87's `/SMaskInData` deciding what is done with it — code 2 being the
/// premultiplied one. The confined decoder recognises kind 1 alone, so a kind-2 channel arrives
/// as one more colour component and the count §7.4.9 binds fails. Moved over only where the box
/// names exactly one such channel, it is the last component, and no `cmap` box re-addresses the
/// components (I.5.3.5), which is the layout the raster is in.
fn premultiplied_opacity_channel(raster: &mut pdf_sandbox::Raster, data: &[u8]) {
    const PREMULTIPLIED_OPACITY: u16 = 2;
    if raster.has_opacity || raster.components < 2 {
        return;
    }
    let Ok(headers) = crate::jpeg2000::Headers::parse(data) else {
        return;
    };
    if headers.component_mapping {
        return;
    }
    let mut opacity = headers
        .channels
        .iter()
        .filter(|channel| channel.kind != crate::jpeg2000::Channel::COLOUR);
    let (Some(only), None) = (opacity.next(), opacity.next()) else {
        return;
    };
    if only.kind == PREMULTIPLIED_OPACITY
        && only.channel == u16::from(raster.components.saturating_sub(1))
    {
        raster.components = raster.components.saturating_sub(1);
        raster.has_opacity = true;
    }
}

/// Reads a codestream's supposed opacity channel as colour where ISO 32000-2 §7.4.9 says to.
///
/// §7.4.9, of a dictionary that states its own `/ColorSpace`:
///
/// > If present, it shall determine how the image samples are interpreted, and the colour
/// > space specifications in the JPEG 2000 data shall be ignored. The number of ordinary
/// > colour channels in the JPEG 2000 data shall match the number of components in the
/// > colour space
///
/// *Which* of a codestream's channels is an opacity channel is read off those same colour
/// space specifications — the JP2 channel-definition box sits beside them — so a bare
/// codestream, which carries no boxes at all, has both synthesised for it by the codec. A
/// fourth channel beside a synthesised three-component space is then taken for opacity, and
/// the count the sentence above binds is one short. The clause sets that reading aside, and
/// Table 87 makes it moot from the other side: with `/SMaskInData` 0 or absent, encoded
/// soft-mask information is ignored, so nothing is lost by reading the channel as colour.
///
/// Narrow on purpose, which is trap 11's rule about a condition rather than a count: a file
/// that *states* an opacity channel by writing a non-zero `/SMaskInData` is believed, and so
/// is one whose ordinary channels already match the declared space. Only where taking the
/// supposed opacity channel for an ordinary one makes the clause's sentence true is the
/// codec's guess set aside — which is what `stated_without_opacity` is.
///
/// # Errors
///
/// Where the channel count still disagrees with the colour space's, which is the sentence
/// above unsatisfiable either way round.
fn read_the_supposed_opacity_channel(
    raster: &mut pdf_sandbox::Raster,
    space: &crate::colour::ColourSpace,
    stated_without_opacity: bool,
) -> Result<(), ImageError> {
    if stated_without_opacity
        && raster.has_opacity
        && space.components() != usize::from(raster.components)
        && space.components() == raster.channels()
    {
        raster.components = raster.components.saturating_add(1);
        raster.has_opacity = false;
    }
    if space.components() != usize::from(raster.components) {
        return Err(ImageError::Malformed {
            detail: format!(
                "the colour space takes {} components but the codestream has {}",
                space.components(),
                raster.components
            ),
        });
    }
    Ok(())
}

/// §8.9.6.4's ranges where the raster can hold them, and a sentence where it cannot.
///
/// The ranges were bounded at parse time by the depth [`jpx_sample_domain`] read out of this
/// codestream's headers, and the samples arrive at the depth the confined decoder read out of
/// the same field. The two are one number in every codestream either can read, so a range above
/// what the raster can hold says the two readings parted — and a comparison in a domain the
/// samples are not in is what §8.9.6.4 is least served by. The image is still painted, because
/// the mask is the only part that cannot be answered, and the sentence travels beside it rather
/// than instead of it (ADR 1242).
fn colour_key_in_the_rasters_domain<'a>(
    colour_key: Option<&'a [(u32, u32)]>,
    raster: &pdf_sandbox::Raster,
) -> KeyedSamples<'a> {
    match colour_key {
        Some(ranges)
            if ranges
                .iter()
                .any(|(_, high)| u64::from(*high) > raster.max_sample()) =>
        {
            KeyedSamples {
                ranges: None,
                shortfall: Some(format!(
                    "colour-key /Mask ranges bounded by the depth this codestream's headers \
                     state, against samples the decoder delivered at {} bits; the ranges are \
                     not compared and the image is painted whole (§8.9.6.4)",
                    raster.precision
                )),
            }
        }
        other => KeyedSamples {
            ranges: other,
            shortfall: None,
        },
    }
}

/// What [`colour_key_in_the_rasters_domain`] answers: the ranges to apply, and the sentence
/// where they were dropped.
struct KeyedSamples<'a> {
    /// §8.9.6.4's ranges, where the raster's samples are in the domain they are bounded by.
    ranges: Option<&'a [(u32, u32)]>,
    /// See [`Parts::shortfall`].
    ///
    /// [`Parts::shortfall`]: super::Parts::shortfall
    shortfall: Option<String>,
}

/// A JPEG 2000 image whose dictionary makes it a stencil mask.
///
/// ISO 32000-2 §7.4.9's last bullet, of a dictionary whose `/ImageMask` is true:
///
/// > the JPEG 2000 data shall provide a single colour channel with 1-bit samples
///
/// Those samples arrive scaled to eight bits, so the two values are 0 and 255 and the
/// threshold between them is anywhere in between. The raster's own grid throughout, which for
/// a reduced decode is not the dictionary's.
///
/// This is the one place the filter's `/Decode` is read whatever `/ColorSpace` says, which is
/// [`jpx_decode`]'s bullet read from its other end — its closing clause exempts a stencil.
///
/// # And an opacity channel beside it
///
/// A non-zero `/SMaskInData` puts §11.6.5.2's opacity in the codestream, and §7.4.9 says how
/// many: "there shall be only one opacity channel in the JPEG 2000 data and it shall apply to all
/// colour channels". It is read into [`SamplesOnGrid::stencil_opacity`], a plane of its own, and
/// not into the alpha channel, because §11.6.4.2 has already given that channel the stencil's
/// shape — "\[f]or image masks (8.9.6.2, "Stencil masking"), the shape shall be 1.0 for painted
/// areas and 0.0 for masked areas" — and the pair is carried apart for the reason an `/SMask`'s
/// is (ADR 1218, ADR 1279).
///
/// Table 87's code 2 says the data stream's colour channels were premultiplied with the opacity
/// channel, so a stencil sample is compared with the midpoint scaled by its own opacity: `c × a > m × a`
/// is the undone comparison `c > m`, in integers. Where the opacity is zero the product is zero
/// whatever the stencil said, the sample is unrecoverable, and it is read as masked — which marks
/// nothing either way, since its opacity is zero too.
fn jpx_stencil(
    document: &Document,
    dict: &Dictionary,
    raster: &pdf_sandbox::Raster,
    fill: pdf_render::Color,
    opacity_channel: JpxOpacity,
) -> Result<SamplesOnGrid, ImageError> {
    let JpxOpacity {
        use_opacity,
        premultiplied,
    } = opacity_channel;
    let channels = raster.channels();
    let components = usize::from(raster.components);
    let pixels = (raster.width as usize).saturating_mul(raster.height as usize);
    let highest = raster.max_sample();
    let midpoint = highest / 2;
    let opacity_of = |pixel: usize| {
        raster
            .sample(pixel.saturating_mul(channels).saturating_add(components))
            // not a repair: a sample index into a raster this reader decoded, not a value the file
            // states.
            .unwrap_or(highest)
    };
    let samples: Vec<u8> = (0..pixels)
        .map(|pixel| {
            let at = pixel.saturating_mul(channels);
            u8::from(raster.sample(at).is_some_and(|value| {
                if use_opacity && premultiplied {
                    value.saturating_mul(highest) > midpoint.saturating_mul(opacity_of(pixel))
                } else {
                    value > midpoint
                }
            }))
        })
        .collect();
    let stencil_opacity = use_opacity.then(|| {
        SoftMaskAtDeviceScale::grey_plane(
            raster.width,
            raster.height,
            (0..pixels)
                .map(|pixel| scaled_to_byte(opacity_of(pixel), highest))
                .collect(),
        )
    });
    let packed = pack_bits(&samples, raster.width, raster.height);
    Ok(SamplesOnGrid {
        samples: unpack(
            &packed,
            raster.width,
            raster.height,
            &Samples {
                bits: 1,
                space: &ColourSpace::Mask,
                decode: &Decode::read(document, dict, &ColourSpace::Mask, 1),
                // A stencil has no colour components for §8.9.6.4 to range over.
                colour_key: None,
                fill,
                // A stencil carries no colour, so nothing here depends on what the samples are
                // composited into; the fill has been redirected already.
                into: &Conversion::device(),
                // Nor is there a component for Table 144's matte colour to have been blended
                // into: §8.9.6.2's stencil states where the page is marked and nothing else.
                matte: None,
            },
        )?,
        grid: (raster.width, raster.height),
        opacity_included: use_opacity,
        stencil_opacity,
        shortfall: None,
        mask_in_alpha: false,
        layout: pdf_render::SampleLayout::Rgba,
        window: None,
        told: Vec::new(),
        coarse: false,
    })
}

/// §8.9.5.2's map for a JPEG 2000 image, or Table 88's defaults where the clause silences it.
///
/// ISO 32000-2 §7.4.9, the last-but-one of the bullets that constrain an image dictionary:
///
/// > If ColorSpace is absent, then the Decode array shall be ignored unless ImageMask is true
///
/// The condition is `/ColorSpace`'s **absence** and nothing else, and Table 87's own `/Decode`
/// row states it the same way round. So a dictionary that *does* state its colour space states
/// how its samples map into that space too, exactly as it would under any other filter — this
/// is the one entry of the three §7.4.9 rearranges that the codestream does **not** take over,
/// because a codestream says what its samples are and never what a producer meant them to
/// mean. `stated` is that condition, answered by the caller, which has already resolved the
/// entry.
///
/// Where the array is absent Table 88's defaults apply and the map is the identity on every
/// device space, so building it unconditionally costs a table per component and says which
/// sentence is being obeyed. It also carries a space's own *units*, which the flat division by
/// 255 this replaced could not: an `Indexed` space's default is `[0 2^n − 1]`, so an index is
/// passed through rather than turned into a fraction.
///
/// The depth is the raster's own, which Table 87 makes this processor's to determine — "\[t]he
/// bit depth is determined by the PDF processor in the process of decoding the JPEG 2000
/// image" — and which `pdf_sandbox` answers with the codestream's wherever its components
/// agree on one (ADR 1242). §8.9.5.2's map is linear in the sample, so the pair still lands
/// D min at sample 0 and D max at the largest sample, which is what the pair means.
fn jpx_decode(
    document: &Document,
    dict: &Dictionary,
    space: &crate::colour::ColourSpace,
    stated: bool,
    bits: u32,
) -> Decode {
    let mapped = ColourSpace::Resolved(space.clone());
    if stated {
        Decode::read(document, dict, &mapped, bits)
    } else {
        Decode::from_pairs(&[], &mapped, bits)
    }
}

/// What `/SMaskInData` said about the opacity channel that came with the samples.
///
/// Two booleans that are read together and mean nothing apart: Table 87 gives code 1 and code 2
/// the same answer to the first question and different answers to the second.
#[derive(Clone, Copy)]
struct JpxOpacity {
    /// Whether the channel after the colour components is opacity (`/SMaskInData` 1 or 2).
    use_opacity: bool,
    /// Whether the colour components were multiplied by it (`/SMaskInData` 2).
    premultiplied: bool,
}

/// Converts decoded JPEG 2000 samples into straight-alpha RGBA8.
///
/// `colour_key` is §8.9.6.4's ranges, one per colour component, applied here for the reason
/// `jpeg_colour_key` gives on the other lossy filter: the test is on the components "before
/// decoding", which are the samples this loop reads, and the conversion below replaces them.
///
/// **The samples are read at the raster's own precision**, which for a codestream of more than
/// eight bits a component is the codestream's (`pdf_sandbox::Raster::precision`, ADR 1242). So
/// the range test is the comparison §8.9.6.4 states — its integers are in the domain the file
/// wrote them in — and the eight-bit raster this returns is reached afterwards, through
/// §8.9.5.2's map. The opacity channel is scaled here instead, because RGBA8 is what an
/// `Image` carries and an alpha has no `/Decode` entry to carry it.
fn jpx_samples_to_rgba(
    raster: &pdf_sandbox::Raster,
    space: &crate::colour::ColourSpace,
    reading: &JpxReading,
    opacity_channel: JpxOpacity,
    colour_key: Option<&[(u32, u32)]>,
    into: &Conversion,
    matte: Option<&Prematte>,
) -> Arc<Vec<u8>> {
    let JpxOpacity {
        use_opacity,
        premultiplied,
    } = opacity_channel;
    let channels = raster.channels();
    let components = usize::from(raster.components);
    let pixels = (raster.width as usize).saturating_mul(raster.height as usize);
    let highest = raster.max_sample();
    let mut answer = super::unpack::shared_raster(pixels.saturating_mul(4));
    let (out, _) = Arc::make_mut(&mut answer).as_chunks_mut::<4>();
    let mut values = vec![0f32; components];
    for (pixel, rgba) in out.iter_mut().enumerate() {
        let base = pixel.saturating_mul(channels);
        let sample = |channel: usize| raster.sample(base.saturating_add(channel));
        // §8.9.6.4: "[s]amples in the image that fall within this range shall not be painted".
        // The same answer `unpack` gives a masked sample — its position, and no opacity at all —
        // taken before the map below, because that is what turns a sample into a colour.
        if colour_key.is_some_and(|ranges| {
            ranges.iter().enumerate().all(|(component, (low, high))| {
                sample(component)
                    .is_some_and(|raw| raw >= u64::from(*low) && raw <= u64::from(*high))
            })
        }) {
            continue;
        }
        let opacity = use_opacity.then(|| sample(components)).flatten();
        let alpha = opacity.map_or(255, |raw| scaled_to_byte(raw, highest));
        // Straight alpha is what `Image` documents and what both backends expect, so the
        // multiplication the producer did is undone here, on the samples it was done to and
        // before either map below turns one into a value: a map whose range does not start at
        // zero carries a multiplied sample to no multiple of its value.
        let multiplier = opacity.filter(|opacity| premultiplied && *opacity != 0);
        // not a repair: a sample index into a raster this reader decoded, not a value the file
        // states.
        let raw = |component: usize| sample(component).unwrap_or(0);
        match reading {
            // The map carries the space's own units with it, which is what the flat division by
            // 255 this replaced could not: Table 88 gives an `Indexed` space `[0 2^n − 1]`, so an
            // index is passed through rather than turned into a fraction, and a `Lab` space's
            // lightness runs to 100.
            JpxReading::Mapped(decode) => {
                for (component, slot) in values.iter_mut().enumerate() {
                    let raw = raw(component);
                    *slot = match multiplier {
                        Some(opacity) => {
                            decode.value_between(component, unmultiplied(raw, opacity, highest))
                        }
                        // not a repair: past `usize` a sample saturates rather than wrapping,
                        // which no 38-bit one reaches on a 64-bit `usize`.
                        None => decode.value(component, usize::try_from(raw).unwrap_or(usize::MAX)),
                    };
                }
            }
            // PIMA 7667's own equations take the integers to the encoding's components; §7.4.9
            // ignores `/Decode` where the dictionary states no `/ColorSpace`, so no map stands
            // between them.
            JpxReading::Extended(extended) => {
                let codes = [0, 1, 2].map(|component| {
                    let raw = raw(component);
                    pima_code(multiplier.map_or(raw, |opacity| {
                        #[expect(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            reason = "held to the raster's highest sample, which is a `u64`"
                        )]
                        let nearest = unmultiplied(raw, opacity, highest).round() as u64;
                        nearest
                    }))
                });
                for (slot, component) in values.iter_mut().zip(extended.components(codes)) {
                    *slot = component;
                }
            }
        }
        // §11.6.5.2's inversion, before the space is consulted and after §8.9.5.2's map, which
        // is where the clause puts it. §7.4.9's own premultiplication above is a different
        // entry with a different weight — `/SMaskInData`'s opacity channel, not `/SMask`'s
        // samples — and the two are undone in the order the raster carries them.
        if let Some(matte) = matte {
            matte.restore(&mut values, pixel, &|component| match reading {
                JpxReading::Mapped(_) => space.component_range(component),
                JpxReading::Extended(extended) => extended.component_range(component),
            });
        }
        let colour = match reading {
            JpxReading::Mapped(_) => into.paint(space, &values),
            JpxReading::Extended(extended) => {
                let three =
                    // not a repair: a component of a colour this reader built, not a value the file
                    // states.
                    [0, 1, 2].map(|component| values.get(component).copied().unwrap_or(0.0));
                into.paint(space, &extended.lab_d50(three))
            }
        };
        *rgba = [
            channel(colour.r),
            channel(colour.g),
            channel(colour.b),
            alpha,
        ];
    }
    answer
}

/// How a `JPXDecode` image's decoded integers become the values its colour space is painted with.
enum JpxReading {
    /// §8.9.5.2's map into a space of §8.6's: the dictionary's, or the codestream's where the
    /// codec's answer or this crate's own describes it as one.
    Mapped(Decode),
    /// PIMA 7667's e-sRGB or e-sYCC, which no §8.6 space describes: the encoding's own equations
    /// take the integers to its components, and [`ExtendedSrgb::lab_d50`] takes those to the
    /// connection space's L\*a\*b\*, which [`ExtendedSrgb::connection_space`] paints (ADR 2292).
    Extended(ExtendedSrgb),
}

/// A colour sample as it was before Table 87's code 2 multiplied it by `opacity`, all three of one
/// `highest`-bounded domain.
///
/// ISO 32000-2 §7.4.9:
///
/// > A premultiplied opacity channel shall provide samples that have been multiplied into the
/// > colour samples of those channels with which it is associated.
///
/// Not rounded, and held to the domain, which a producer's own rounding can carry the quotient
/// past. `opacity` is not zero: the colour under a fully transparent pixel is not recoverable and
/// not visible, so a caller leaves its sample alone.
#[expect(
    clippy::cast_precision_loss,
    reason = "a sample is at most 38 bits, which every f64 represents exactly"
)]
fn unmultiplied(raw: u64, opacity: u64, highest: u64) -> f64 {
    (raw as f64 * highest as f64 / opacity as f64).min(highest as f64)
}

/// A sample of `highest`-bounded domain as the byte an RGBA8 alpha channel takes.
///
/// An opacity has no `/Decode` entry to carry it into the raster's eight bits the way
/// §8.9.5.2's map carries a colour component, so the one linear map the domain admits is
/// applied here: 0 stays 0 and `highest` becomes 255.
fn scaled_to_byte(raw: u64, highest: u64) -> u8 {
    if highest == 0 {
        return 255;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "both are at most 65535, which every f32 represents exactly"
    )]
    let fraction = raw as f32 / highest as f32;
    channel(fraction)
}

/// The JPEG 2000 data the confined decoder is handed, and the space its samples are read in
/// where that is this crate's to state rather than the codec's.
struct JpxColourChoice<'a> {
    /// The data, with every colour specification box the choice sets aside made a Free box.
    data: std::borrow::Cow<'a, [u8]>,
    /// The space, where the kept specification is one the codec does not describe in a way this
    /// crate draws: T.801's enumerated CIE Lab, which the codec hands back as ICC-encoded
    /// L\*a\*b\* under an abstract profile ISO 32000-2 §8.6.5.5 admits for no colour space.
    space: Option<crate::colour::ColourSpace>,
    /// PIMA 7667's encoding, where the kept specification is e-sRGB or e-sYCC: every `colr` box
    /// is then a Free box, so the codec hands back the integers untouched, and this crate reads
    /// them by the encoding's own equations ([`JpxReading::Extended`]).
    extended: Option<ExtendedEncoding>,
    /// What reading each ICC profile the ranking came to met, and whether the profile was read.
    met: Vec<(crate::icc::Met, bool)>,
}

/// The enumerated colour spaces the codec draws as their definitions state, besides CIE Lab.
///
/// Part 1 Table I-10's sRGB (16) and greyscale (17), and T.801 Table M.25's CMYK (12), sYCC (18)
/// and ROMM-RGB (21). ROMM-RGB is the codec's own profile: its defining text, PIMA 7666, is not
/// held, and `tests/jpx_enumerated_spaces.rs` pins what the held texts fix of it, that three equal
/// components are a neutral colour. sYCC is drawn by this crate, by PIMA 7667's normative Annex C
/// ([`SYCC`], ADR 2863), and is listed here for the one codestream Annex C does not describe —
/// three components of differing depths — which the codec's matrix draws. Two more T.801 Table
/// M.25 lists are drawn by this crate, from the held PIMA 7667 (A348): e-sRGB ([`E_SRGB`]) and
/// e-sYCC ([`E_SYCC`]), which [`jpx_drawn`] reads.
///
/// CIE Jab (19) is not drawn, and two sentences of §7.4.9 bear on it separately. One binds the
/// producer: data used in image `XObject`s
///
/// > shall be limited to the JPX baseline set of features,
///
/// with Issue #29 (published on pdf-issues.pdfa.org) striking `except for` and writing *excluding
/// enumerated colour space 19 (`CIEJab`).* — so a file that states 19 is not a conforming one. The
/// other binds this reader, and the producer's exclusion does not lift it: "PDF processors shall
/// support the JPX baseline set of enumerated colour spaces", and T.801's baseline includes 19.
/// Drawing it depends on the unheld CIE Publication 131, whose purchase the owner declines (A348),
/// so 19 takes §7.4.9's fallback as a declared departure from the reader's sentence, not as an
/// inference from the producer's (ADRs 1383, 2187, 2292).
const JPX_ENUMERATED_DRAWN: [u32; 5] = [12, 16, 17, 18, 21];

/// T.801 Table M.25's 20, e-sRGB, which it hands to PIMA 7667.
const E_SRGB: u32 = 20;

/// T.801 Table M.25's 24, e-sYCC, PIMA 7667's Annex B.
const E_SYCC: u32 = 24;

/// T.801 Table M.25's 18, sYCC, which PIMA 7667's Annex C converts to e-sRGB.
const SYCC: u32 = 18;

/// What an `EnumCS` of PIMA 7667's is called, for a sentence about it.
fn extended_name(encoding: ExtendedEncoding) -> &'static str {
    match encoding {
        ExtendedEncoding::Rgb => "enumerated colour space 20 (e-sRGB, PIMA 7667)",
        ExtendedEncoding::Ycc => "enumerated colour space 24 (e-sYCC, PIMA 7667 Annex B)",
        ExtendedEncoding::SrgbYcc => "enumerated colour space 18 (sYCC, PIMA 7667 Annex C)",
    }
}

/// Whether every pixel of a raster in one of PIMA 7667's encodings states a colour inside
/// sRGB's gamut ([`ExtendedSrgb::within_srgb`]).
fn every_pixel_within_srgb(raster: &pdf_sandbox::Raster, extended: ExtendedSrgb) -> bool {
    let channels = raster.channels();
    let pixels = (raster.width as usize).saturating_mul(raster.height as usize);
    (0..pixels).all(|pixel| {
        let base = pixel.saturating_mul(channels);
        let codes =
            // not a repair: a sample index into a raster this reader decoded, not a value the file
            // states.
            [0, 1, 2].map(|component| {
                pima_code(raster.sample(base.saturating_add(component)).unwrap_or(0))
            });
        extended.within_srgb(codes)
    })
}

/// A sample as the code PIMA 7667's equations take. Its encodings are sixteen bits at most, so a
/// sample past `u32` is no code of theirs, and `u32::MAX` lies outside every encoding's range:
/// [`ExtendedSrgb::within_srgb`] answers no for it rather than for a code cut to fit.
fn pima_code(sample: u64) -> u32 {
    // not a repair: PIMA 7667's encodings are sixteen bits at most, so `u32::MAX` is a code
    // outside every one of them, and `within_srgb` answers no for it.
    u32::try_from(sample).unwrap_or(u32::MAX)
}

/// A writer's whole-resolution raster of `data`, its stated size held to the dictionary's.
///
/// §7.4.9: "Width and Height shall match the corresponding width and height values in the JPEG
/// 2000 data".
fn writer_raster(
    data: &[u8],
    (indices, samples): (bool, u64),
    (width, height): (u32, u32),
) -> Result<pdf_sandbox::Raster, ImageError> {
    let decoded = pdf_sandbox::decode(&Request::JpxWhole {
        data,
        indices,
        samples,
    })
    .map_err(ImageError::from)?;
    let Decoded::Raster(raster) = decoded else {
        return Err(ImageError::Malformed {
            detail: "JPEG 2000 did not decode to component samples".to_owned(),
        });
    };
    if (raster.stated_width, raster.stated_height) != (width, height) {
        return Err(ImageError::Malformed {
            detail: format!(
                "JPEG 2000 data states {}x{} but the dictionary says {width}x{height}",
                raster.stated_width, raster.stated_height
            ),
        });
    }
    Ok(raster)
}

/// The refusal a writer is given for samples in one of PIMA 7667's encodings (ADRs 2293, 2863).
fn refused_for_a_writer(extended: ExtendedSrgb) -> ImageError {
    let outside = if extended.encoding() == ExtendedEncoding::SrgbYcc {
        " with a colour outside sRGB's gamut"
    } else {
        ""
    };
    ImageError::UnsupportedColourSpace {
        space: format!(
            "JPEG 2000 {}{outside}, which no PDF colour space restates for its samples to be carried in",
            extended_name(extended.encoding())
        ),
    }
}

/// Who turns an sYCC codestream's integers into colours.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sycc {
    /// PIMA 7667's Annex C, in this crate, so that a colour outside sRGB's gamut reaches the
    /// destination as the encoding states it: the reader's choice.
    ByAnnexC,
    /// The codec's own matrix, clipped to sRGB: a writer's, once every pixel is known to lie
    /// inside the gamut, where the two agree.
    ByTheCodec,
}

/// The encoding a raster's integers are read by, where the choice kept one of PIMA 7667's and
/// the codec delivered three colour components at a depth the encoding is defined at.
///
/// The depth is the raster's because the integers are at it; [`jpx_drawn`] read the same field
/// from the headers to rank the specification, and a codec answering otherwise leaves §7.4.9's
/// fallback rather than an equation evaluated at a depth it was not written for.
fn extended_on(
    encoding: Option<ExtendedEncoding>,
    raster: &pdf_sandbox::Raster,
) -> Option<ExtendedSrgb> {
    encoding
        .filter(|_| raster.components == 3)
        .and_then(|encoding| ExtendedSrgb::new(encoding, raster.precision))
}

/// The one depth a codestream's first three components share, unsigned, or `None`.
///
/// PIMA 7667's equations take three components of one depth — e-sRGB's `n` and e-sYCC's `m` are
/// each one number for the three channels — and a signed component is no integer the equations
/// read.
fn shared_colour_depth(headers: &crate::jpeg2000::Headers<'_>) -> Option<u8> {
    let depths = headers.component_depths();
    let colour = depths.get(..3)?;
    let first = colour.first()?;
    colour
        .iter()
        .all(|depth| depth.bits == first.bits && !depth.signed && !first.signed)
        .then_some(first.bits)
}

/// Which of a `JPXDecode` image's colour specifications its samples are read through.
///
/// ISO 32000-2 §7.4.9 decides it in three sentences, and the codec knows none of them:
///
/// > If present, it shall determine how the image samples are interpreted, and the colour space
/// > specifications in the JPEG 2000 data shall be ignored.
///
/// > If multiple colour space specifications are given in the JPEG 2000 data, a PDF processor
/// > should attempt to use the one with the highest precedence and best approximation value. If
/// > the colour space is given by an unsupported ICC profile, the next lower colour space, in
/// > terms of precedence and approximation value, shall be used. If no supported colour space is
/// > found, the colour space used shall be DeviceGray , DeviceRGB , or DeviceCMYK , depending on
/// > the whether the number of ordinary channels in the JPEG 2000 data is 1, 3, or 4.
///
/// The codec reads the first `colr` box, as part 1's I.5.3.3 tells a JP2 reader to, converts
/// some enumerated spaces before its samples leave it, and refuses the image outright over a
/// space it does not know. So the choice is made here, from [`crate::jpeg2000::Headers`], and
/// handed over as the data itself: every specification set aside becomes a Free box (T.801
/// M.11.20) and the kept one is the first the codec meets. A dictionary stating a space sets
/// all of them aside; otherwise they are ranked by precedence, then by approximation (1 best,
/// 4 worst, and part 1's 0 — no statement — after those), then in file order, and the first this
/// crate draws is kept. Where none is, none is kept, and the codec's own fallback is the one the
/// third sentence names. ADR 1383.
fn jpx_colour_choice(data: &[u8], declared: bool, sycc: Sycc) -> JpxColourChoice<'_> {
    let borrowed = || JpxColourChoice {
        data: std::borrow::Cow::Borrowed(data),
        space: None,
        extended: None,
        met: Vec::new(),
    };
    let Ok(headers) = crate::jpeg2000::Headers::parse(data) else {
        return borrowed();
    };
    if headers.colour.is_empty() {
        return borrowed();
    }
    if declared {
        return JpxColourChoice {
            data: std::borrow::Cow::Owned(headers.keeping_colour(data, None, None)),
            space: None,
            extended: None,
            met: Vec::new(),
        };
    }
    let mut met = Vec::new();
    let Some((index, colour, drawn)) = jpx_ranked_drawn(&headers, sycc, &mut met) else {
        return JpxColourChoice {
            data: std::borrow::Cow::Owned(headers.keeping_colour(data, None, None)),
            space: None,
            extended: None,
            met,
        };
    };
    if let JpxDrawn::Extended(encoding) = drawn {
        return JpxColourChoice {
            data: std::borrow::Cow::Owned(headers.keeping_colour(data, None, None)),
            space: None,
            extended: Some(encoding),
            met,
        };
    }
    // T.801 M.11.7.3.2 lays the Any ICC method's field out as part 1's restricted one, which
    // is the only one the codec reads a profile from.
    let method = (colour.method == crate::jpeg2000::ColourSpecification::ANY_ICC)
        .then_some(crate::jpeg2000::ColourSpecification::RESTRICTED_ICC);
    let data = if index == 0 && method.is_none() {
        std::borrow::Cow::Borrowed(data)
    } else {
        std::borrow::Cow::Owned(headers.keeping_colour(data, Some(index), method))
    };
    let space = match drawn {
        JpxDrawn::ByTheCodec | JpxDrawn::Extended(_) => None,
        JpxDrawn::As(space) => Some(space),
    };
    JpxColourChoice {
        data,
        space,
        extended: None,
        met,
    }
}

/// Records what the ICC profiles of a JPEG 2000 image's colour specifications met, and answers it for
/// the page: a profile that is damaged is the file's departure and a repair, and one past a bound of
/// this reader's a refusal. §7.4.9 has the next specification used where the profile is
/// "unsupported", and one of a later version than this reader reads is that and is not said, as an
/// `ICCBased` space's is not (ADR 10477).
fn tell_of_the_profiles(document: &Document, met: &[(crate::icc::Met, bool)]) -> Vec<Told> {
    let mut told = Vec::new();
    for (met, read) in met {
        for class in &met.repaired {
            // The class of an `ICCBased` space's profile says that its alternate was drawn, which
            // a colour specification has none of.
            let class = if class.name == pdf_colour::repair::ICC_PROFILE_UNUSABLE.name {
                &crate::repair::JPX_PROFILE_UNUSABLE
            } else {
                *class
            };
            document.record_repair(class, Site::WholeFile);
            told.push(Told::Repaired(class));
        }
        if let Some(over) = met.over {
            document.record_cut(over.cut_at(Site::WholeFile));
            if !read {
                told.push(Told::Refused(Refusal {
                    refused: Refused::Profile,
                    bound: Some(over.bound.name),
                    fallback: Fallback::NextSpecification,
                }));
            }
        }
    }
    told
}

/// The colour specification §7.4.9's ranking keeps among those this crate draws: by precedence,
/// then by approximation (1 best, 4 worst, and part 1's 0 after those), then in file order, the
/// first [`jpx_drawn`] answers. `None` where it draws none, which leaves the codec's own fallback.
/// What each ICC profile read on the way met is added to `met`, with whether it was read.
fn jpx_ranked_drawn<'h, 'a>(
    headers: &'h crate::jpeg2000::Headers<'a>,
    sycc: Sycc,
    met: &mut Vec<(crate::icc::Met, bool)>,
) -> Option<(
    usize,
    &'h crate::jpeg2000::ColourSpecification<'a>,
    JpxDrawn,
)> {
    let mut ranked: Vec<(usize, &crate::jpeg2000::ColourSpecification<'_>)> =
        headers.colour.iter().enumerate().collect();
    ranked.sort_by_key(|(index, colour)| {
        let approximation = if colour.approximation == 0 {
            u8::MAX
        } else {
            colour.approximation
        };
        (std::cmp::Reverse(colour.precedence), approximation, *index)
    });
    ranked.into_iter().find_map(|(index, colour)| {
        jpx_drawn(colour, headers, sycc, met).map(|drawn| (index, colour, drawn))
    })
}

/// Which of a `JPXDecode` image's colour specification boxes this crate draws its samples
/// through, as its index among the boxes [`crate::jpeg2000::Headers::parse`] reads, where the
/// image's dictionary states no `/ColorSpace` (ISO 32000-2 §7.4.9).
///
/// It is the choice [`jpx_samples`] makes, by the same function, so a caller that keeps one box
/// and removes the others — the PDF/A converter's colour-specification remedy — keeps the box
/// this viewer drew. `None` where the data is not read, states no box, or states none this crate
/// draws, in which case §7.4.9's device-space fallback is what was drawn.
#[must_use]
pub fn jpx_drawn_specification(data: &[u8]) -> Option<usize> {
    // not a repair: data whose headers do not parse states no box this crate draws, which is what
    // `None` answers, and `jpx_colour_choice` leaves such data to the codec the same way.
    let headers = crate::jpeg2000::Headers::parse(data).ok()?;
    jpx_ranked_drawn(&headers, Sycc::ByAnnexC, &mut Vec::new()).map(|(index, _, _)| index)
}

/// How this crate draws a colour specification it draws at all.
enum JpxDrawn {
    /// Through the codec's own answer: its gray, RGB or CMYK, or the profile it hands back.
    ByTheCodec,
    /// In a space of this crate's, which the codec's answer does not describe.
    As(crate::colour::ColourSpace),
    /// By PIMA 7667's equations, from integers the codec is asked not to interpret.
    Extended(ExtendedEncoding),
}

/// Whether this crate draws one colour specification, and in which space where that is its own.
///
/// `None` for a specification it does not draw. Enumerated CIE Lab is drawn as §8.6.5.4's `Lab`:
/// the codec applies T.801's Equation M-18 with `EP`'s ranges and offsets, or M.11.7.4.1's
/// defaults, and returns lightness over 0 to 100 and a\* and b\* offset by 128, which is `Lab`'s
/// default `Decode` over a `Range` of `[-128 127 -128 127]`. The codec reads no `IL`, and the
/// space carries it instead: the white point of the illuminant the field names, which the `Lab`
/// adapts onto D50 as every CIE-based space is adapted. A code neither T.801 nor T.4 defines names
/// no white point and is not drawn, which leaves §7.4.9's fallback (ADR 1713).
///
/// e-sRGB and e-sYCC are drawn where the codestream's first three components share a depth
/// PIMA 7667 defines the encoding at — section 4.1's 10, 12 and 16 bits for e-sRGB, any depth for
/// Annex B's e-sYCC — and the next specification is tried where they do not (ADR 2292). sYCC is
/// drawn by Annex C where its three components share one unsigned depth, which is C7 and C8's `m`,
/// and by the codec's matrix where they do not; a writer asks for the codec's matrix outright
/// ([`Sycc::ByTheCodec`]), once it knows every pixel lies inside sRGB's gamut (ADR 2863).
fn jpx_drawn(
    colour: &crate::jpeg2000::ColourSpecification<'_>,
    headers: &crate::jpeg2000::Headers<'_>,
    sycc: Sycc,
    met: &mut Vec<(crate::icc::Met, bool)>,
) -> Option<JpxDrawn> {
    match (colour.method, colour.enumerated, colour.profile) {
        (_, Some(SYCC), _) if sycc == Sycc::ByAnnexC => Some(
            shared_colour_depth(headers)
                .and_then(|bits| ExtendedSrgb::new(ExtendedEncoding::SrgbYcc, bits))
                .map_or(JpxDrawn::ByTheCodec, |_| {
                    JpxDrawn::Extended(ExtendedEncoding::SrgbYcc)
                }),
        ),
        (_, Some(code @ (E_SRGB | E_SYCC)), _) => {
            let encoding = if code == E_SRGB {
                ExtendedEncoding::Rgb
            } else {
                ExtendedEncoding::Ycc
            };
            shared_colour_depth(headers)
                .and_then(|bits| ExtendedSrgb::new(encoding, bits))
                .map(|_| JpxDrawn::Extended(encoding))
        }
        (_, Some(crate::jpeg2000::ColourSpecification::CIELAB), _) => colour
            .cielab_illuminant()
            .and_then(crate::jpeg2000::Illuminant::white_point)
            .map(|white| {
                JpxDrawn::As(crate::colour::ColourSpace::Lab {
                    white,
                    black: [0.0; 3],
                    range: [-128.0, 127.0, -128.0, 127.0],
                })
            }),
        (_, Some(space), _) => JPX_ENUMERATED_DRAWN
            .contains(&space)
            .then_some(JpxDrawn::ByTheCodec),
        (_, None, Some(profile)) => {
            let mut found = crate::icc::Met::default();
            let parsed = crate::icc::Profile::parse_stated(profile, &mut found);
            met.push((found, parsed.is_some()));
            parsed.map(|_| JpxDrawn::ByTheCodec)
        }
        _ => None,
    }
}

/// Chooses the colour space a JPEG 2000 codestream says its samples are in.
///
/// Reached only when the image dictionary has no `/ColorSpace`; where it has one, §7.4.9
/// gives it the last word — "any colour space specifications in the JPEG 2000 data shall be
/// ignored". Where the codestream's own answer cannot be used — an ICC profile this crate
/// cannot evaluate, or a space it does not recognise — the same clause names the fallback:
/// `DeviceGray`, `DeviceRGB` or `DeviceCMYK` according to whether there are 1, 3 or 4
/// ordinary channels.
fn codestream_colour_space(
    raster: &pdf_sandbox::Raster,
) -> Result<crate::colour::ColourSpace, ImageError> {
    let by_channel_count = || match raster.components {
        1 => Ok(crate::colour::ColourSpace::Gray),
        3 => Ok(crate::colour::ColourSpace::Rgb),
        4 => Ok(crate::colour::ColourSpace::Cmyk),
        other => Err(ImageError::UnsupportedColourSpace {
            space: format!("{other} JPEG 2000 channels"),
        }),
    };

    match &raster.colour {
        pdf_sandbox::Colour::Gray => Ok(crate::colour::ColourSpace::Gray),
        pdf_sandbox::Colour::Rgb => Ok(crate::colour::ColourSpace::Rgb),
        pdf_sandbox::Colour::Cmyk => Ok(crate::colour::ColourSpace::Cmyk),
        pdf_sandbox::Colour::Icc(profile) => {
            crate::icc::Profile::parse(profile).map_or_else(by_channel_count, |profile| {
                Ok(crate::colour::ColourSpace::Icc {
                    profile: Arc::new(profile),
                })
            })
        }
        pdf_sandbox::Colour::Unknown => by_channel_count(),
    }
}

/// How many colour channels a JPEG 2000 image's codestream states, read from its headers alone.
///
/// The count §7.4.9 leaves to the codestream where the image dictionary states no
/// `/ColorSpace`; I.5.3.6's channel definitions are what separate colour from opacity, and
/// [`crate::jpeg2000::Headers::colour_channels`] reads them. `None` where the data cannot be
/// read or states no channels.
pub(super) fn codestream_colour_channels(document: &Document, stream: &Stream) -> Option<usize> {
    let source = document.image_stream(stream)?;
    // not a repair: headers that will not parse state no count, and the caller refuses the key
    // out loud.
    let headers = crate::jpeg2000::Headers::parse(&source.data).ok()?;
    let channels = headers.colour_channels()?;
    // not a repair: a channel count past `usize` is no image this reader decodes, and the caller
    // refuses the key out loud.
    let channels = usize::try_from(channels).ok()?;
    (channels > 0).then_some(channels)
}

/// The bits a JPEG 2000 image's samples reach this crate at, or a sentence saying why no
/// single domain exists.
///
/// ISO 32000-2 Table 87 makes the depth this processor's to determine — "\[t]he bit depth is
/// determined by the PDF processor in the process of decoding the JPEG 2000 image" — and what
/// it determines is the codestream's own, so that §8.9.6.4's ranges are compared in the domain
/// their integers were written in (ADR 1242). `pdf_sandbox::decode` reads the same `Ssiz`
/// precision off the same codestream and hands its samples back at it, which is what makes this
/// answer the raster's as well as the file's.
///
/// Reads the codestream's headers and no samples at all, which is what [`crate::jpeg2000`]
/// exists for — the confined decoder is not started to answer a question about the mask.
///
/// Two cases have no single domain and each is refused by name rather than approximated: a
/// component whose samples are signed, which §8.9.6.4's non-negative integers cannot range
/// over, and components that disagree on a depth, which §8.9.5.2's "can have different values
/// per colour component" allows and which leaves no one number for the ranges to be bounded by.
/// More than sixteen bits is neither this crate's nor the clause's limit but
/// `pdf_sandbox::Raster`'s, and it is named as that.
pub(super) fn jpx_sample_domain(
    document: &Document,
    stream: &Stream,
    indexed: bool,
) -> Result<u32, String> {
    // §7.4.9 gives the dictionary's space precedence over the codestream's own, which is why
    // `decode_jpx` asks the worker for unscaled indices where that space is `Indexed`; the
    // domain is then the table's, which §8.6.6.3 caps at 255 whatever precision the codestream
    // declares.
    if indexed {
        return Ok(JPX_INDEX_BITS);
    }
    let Some(source) = document.image_stream(stream) else {
        return Err(
            "colour-key /Mask on a JPXDecode image whose data this could not read".to_owned(),
        );
    };
    let depths = crate::jpeg2000::Headers::parse(&source.data)
        .map_or_default(|headers| headers.component_depths());
    let Some(first) = depths.first() else {
        return Err(
            "colour-key /Mask on a JPXDecode image whose data states no bit depth, \
                    which §8.9.6.4's ranges are bounded by"
                .to_owned(),
        );
    };
    if !first.signed
        && (1..=JPX_MAX_SAMPLE_BITS).contains(&u32::from(first.bits))
        && depths
            .iter()
            .all(|depth| depth.bits == first.bits && !depth.signed)
    {
        return Ok(u32::from(first.bits));
    }
    let found = depths
        .iter()
        .map(|depth| {
            let sign = if depth.signed { "signed" } else { "unsigned" };
            format!("{} {sign}", depth.bits)
        })
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "colour-key /Mask on a JPXDecode image whose components are {found} bits, which is \
         either signed, wider than the {JPX_MAX_SAMPLE_BITS} bits a sample this decodes to, or \
         more than one domain for §8.9.6.4's ranges to be bounded by"
    ))
}

/// The domain a JPEG 2000 image whose dictionary states an `Indexed` space ranges over.
///
/// §7.4.9 gives that dictionary precedence over the codestream's own space, so the decoder
/// hands the indices back unscaled and §8.6.6.3 caps `hival` at 255 whatever precision the
/// codestream declares.
const JPX_INDEX_BITS: u32 = 8;

/// The widest sample a drawing decode of `pdf_sandbox` hands back, which is this tree's limit and
/// not a clause's; only a writer's whole decode is answered deeper (ADR 2470).
const JPX_MAX_SAMPLE_BITS: u32 = 16;
