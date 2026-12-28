//! `preserve` for a JPEG 2000 image outside the JPX baseline: its codestream kept in a JP2 file,
//! or its samples written again under `FlateDecode` in the colour space its own dictionary
//! states, or as JPEG 2000 again where a component is deeper than any Flate field holds.
//!
//! ISO 19005-2 section 6.2.8.3 and ISO 19005-4 section 6.2.7.3 restrict *JPEG 2000 data* to the
//! JPX baseline set of features, which ITU-T T.801 M.9.2 defines (ADR 1383). Every other
//! sentence of those subclauses is about JPEG 2000 data too, so an image whose samples are
//! carried by another filter is outside all of them; what binds it then is what bound it before —
//! section 6.1.7.2's filters, which admit `FlateDecode`, and section 6.2.4's colour space rules,
//! which bind the same `/ColorSpace` entry the image already states. ADR 1400 is the argument.
//!
//! **Only where the dictionary states `/ColorSpace`.** §7.4.9 has a processor ignore the data's
//! own colour specifications then — "If present, it shall determine how the image samples are
//! interpreted, and the colour space specifications in the JPEG 2000 data shall be ignored" — so
//! the samples are already in the dictionary's domain, and ADR 1371's rule that a codec's output
//! *is* the image's samples makes writing them again a change of encoding and of nothing else.
//! Where the dictionary states none, the data's specification is what the samples mean, and any
//! `/ColorSpace` written beside a Flate copy would be this converter choosing one; that half keeps
//! its refusal ([`super::decision::SHAPES`]). An image mask has no colour space to state and one
//! meaning for its samples, §7.4.9's "single colour channel with 1-bit samples", so it is
//! transcoded as well.
//!
//! **A bare codestream is kept, and given the file structure it lacks.** §7.4.9 has the filter
//! "expect to read a full JPX file structure", and a codestream with no boxes around it fails the
//! baseline for being no JPX file at all; its own `SIZ` states every field of a JP2 header, so
//! `pdf_jpx_write::around` writes the boxes and keeps the codestream byte for byte. Nothing is
//! decoded into the file, so this is tried first, and every shape it does not answer is
//! transcoded as below (ADR 2695).
//!
//! **An opacity channel travels as the soft-mask image Table 87 names.** A non-zero `/SMaskInData`
//! says the codestream carries one, and Table 87 has a processor "create a soft-mask image from the
//! information"; a Flate copy has no channel for it, so the transcode creates that image as an
//! object of its own — `DeviceGray` as Table 143 requires, at the opacity channel's own depth — and
//! names it in `/SMask`. Code 2's colour was multiplied by the opacity, which §11.6.5.2's
//! pre-blending states as a `/Matte` of the colour a zero sample has, the redaction writer's
//! construction (ADR 1277, ADR 1412).
//!
//! The depth is the codestream's: where every component has one depth that Table 87 can state,
//! the samples are written at it and the dictionary's `/Decode` is carried as it stood; otherwise
//! they are written in the field of the widest, eight bits or sixteen, with each component's
//! `/Decode` pair widened from its own depth so that §8.9.5.2's map gives every integer the value
//! it had (the redaction writer's construction, ADR 1371).
//!
//! **A component deeper than sixteen bits goes back into the one filter that holds it.** Table 87
//! gives every filter but `JPXDecode` at most sixteen bits a sample, and §7.4.9 lets a JPEG 2000
//! component be as deep as 38, so a Flate copy has no field for those integers (ADR 2470). They are
//! written again through the tree's lossless writer, `pdf_jpx_write`, as a JP2 file: a plain
//! codestream of one tile inside the boxes of ISO/IEC 15444-1 Annex I, which is inside T.801
//! M.9.2's baseline (M.9.2.3's codestream asks for no extension, M.9.2.4's list holds the
//! enumerated colour space of the file's one specification). ISO 19005-2 section 6.2.8.3 and ISO
//! 19005-4 section 6.2.7.3 then bind the new data and admit it: one or three colour channels, a
//! depth from 1 to 38, and one depth for every colour channel — so the integers of components of
//! different depths keep their values at the widest's depth, and `/Decode` is widened as for a
//! Flate field. An opacity channel is not a colour channel, so the two clauses do not bind its
//! depth or count it: one of another depth than the colour channels is written at its own depth,
//! which the file states in a `bpcc` box (ISO/IEC 15444-1 I.5.3.2), and a grey image beside an
//! opacity channel is one colour channel in a file of two (`doc/questions/A691`, ADR 2521).
//! The dictionary's `/SMaskInData` stays, because the opacity channel travels inside the file.
//! Four colour channels wait for a JPX file, which states a four-channel space (ADR 2484).

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_archive::Outcome;
use pdf_jpx_write::{Colour, Opacity, Plane};
use pdf_model::image::{ImageError, JpxSamples, ORDINARY_JPX_SAMPLES};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use pdf_transform::json::Value;

use super::COMPRESSION_LEVEL;
use super::decision::Because;

/// The requirement whose `preserve` transcodes the image.
pub(super) const SITE: &str = "graphics/jpeg2000-uses-the-baseline-feature-set";

/// Every requirement the same transcode answers, [`SITE`] first.
///
/// ISO 19005-2 section 6.2.8.3 and ISO 19005-4 section 6.2.7.3 state the channel count, the bit
/// depth and the enumerated `CIEJab` colour space of *JPEG 2000 data*, exactly as they state its
/// baseline, so an image whose samples are carried under `FlateDecode` is outside those three
/// sentences for the reason it is outside the first. The shape is the same too: only where the
/// dictionary states `ColorSpace` are the samples already in a domain a copy can keep (ADR 1412).
pub(super) const SITES: [&str; 4] = [
    SITE,
    "graphics/jpeg2000-bit-depth",
    "graphics/jpeg2000-channel-count",
    "graphics/jpeg2000-no-ciejab-colour-space",
];

/// What an operator answering the site with `preserve` is agreeing to.
pub(super) const TRANSCODED: &str = "each JPEG 2000 image outside the JPX baseline whose \
     dictionary states its own ColorSpace keeps its samples. One whose data is a bare codestream \
     is given the JP2 file structure ISO 32000-2 7.4.9 expects, its codestream kept byte for byte \
     (doc/adr/2695); any other is decoded to its samples, at the depth its codestream \
     gives each component, and written again under FlateDecode in that same ColorSpace, or, where \
     a component is deeper than sixteen bits and no Flate field holds it, as a JP2 file of this \
     program's lossless writer. Two costs come with it: the file grows, often by a great deal, \
     and this program's JPEG 2000 decoder's output becomes the archive's copy of the picture, so \
     a fault in that decoder is kept rather than left re-decodable. The report names every image \
     with its size before and after and whether its codestream was kept (doc/adr/1400, \
     doc/adr/2484)";

/// How many samples the transcode decodes, every image together.
///
/// Thirty-two images at [`ORDINARY_JPX_SAMPLES`] each, which is what this site decoded at most
/// while it read the thirty-two places a report keeps: the images are now the requirement's whole
/// population (`doc/adr/2616`), and a file of thousands of small codestreams each stating the
/// decoder's largest picture would otherwise cost thousands of the decoder's longest decodes and
/// hold their samples (trap 305). An image is counted once it is decoded, so the bound is passed
/// by at most one image's samples before the site is refused.
const MAX_TRANSCODED_SAMPLES: u64 = 32 * ORDINARY_JPX_SAMPLES;

/// Why the images were not transcoded.
const SAMPLES_OVER_BUDGET: &str = "the JPEG 2000 images this site answers decode to more samples \
     together than this conversion transcodes, thirty-two images at the ordinary decoder's \
     largest picture (2^31 samples), so they were not all transcoded and a file transcoding some \
     of them would still fail the requirement";

/// Why a finding naming no object cannot be acted on.
const NO_IMAGE_OBJECT: &str = "a JPX baseline failure was reported without the image XObject it \
     is about, so there is no stream to transcode. Writing into an object no finding named would \
     be this converter reading the file a second way";

/// Why an image whose data carries its colour space keeps the refusal.
const THE_DATA_STATES_THE_COLOUR: &str = "a JPEG 2000 image outside the JPX baseline states no \
     ColorSpace, so ISO 32000-2 \u{a7}7.4.9 has a reader take the colour space from the JPEG 2000 \
     data, and that specification is what the samples mean. A Flate copy needs a ColorSpace of \
     its own, and writing one would be this converter deciding what the producer's samples are \
     (doc/adr/1400)";

/// Why a stream whose bytes are not the JPEG 2000 data is left alone.
const NOT_THE_DATA: &str = "a JPEG 2000 image outside the JPX baseline keeps its data in \
     another file, could not be decrypted, or carries it under a filter chain that is not \
     JPXDecode alone, so the stream's own bytes are not the JPEG 2000 data this remedy would \
     decode";

/// Why an image stating both kinds of soft mask is not transcoded.
const TWO_SOFT_MASKS: &str = "a JPEG 2000 image outside the JPX baseline states a non-zero \
     SMaskInData beside an SMask entry, which ISO 32000-2 Table 87 forbids (\"[i]f this entry has \
     a non-zero value, SMask shall not be specified\"), so there is no one soft mask a Flate copy \
     could carry";

/// Why a premultiplied image in an `Indexed` space is not transcoded.
const PREMULTIPLIED_INDICES: &str = "a JPEG 2000 image outside the JPX baseline states \
     SMaskInData 2 over an Indexed space or one whose components do not reach the value a zero \
     sample has, so \
     \u{a7}11.6.5.2's Matte, which states the pre-blending in the parent's own components, has no \
     value that says what the multiplication did";

/// Why an image mask whose data carries opacity is not transcoded.
const OPACITY_OVER_A_STENCIL: &str = "a JPEG 2000 image mask outside the JPX baseline states a \
     non-zero SMaskInData, so its stencil and its opacity are two planes, and ISO 32000-2 Table \
     87 gives an image mask no SMask entry a Flate copy could carry the second in";

/// Why no object number could be found for a soft-mask image.
const NO_NUMBER_FOR_THE_MASK: &str = "a JPEG 2000 image's opacity channel needs a soft-mask image \
     object of its own and no unused object number was found for it";

/// Why an image the codec does not return whole is not transcoded.
const NOT_DECODED_WHOLE: &str = "a JPEG 2000 image outside the JPX baseline was not decoded to \
     its own samples at full resolution within the ordinary decoder's budget, or its codestream \
     requires a feature this tree's decoder does not provide. A reduced resolution level is not \
     the image, and nothing else is a copy of it";

/// Why an image is not transcoded when the worker that decodes it could not be reached.
const DECODER_NOT_REACHED: &str = "a JPEG 2000 image outside the JPX baseline was not decoded \
     because the sandbox worker that runs its codec could not be reached: it was not found, \
     would not start, or was built from another tree. Nothing is known about the image, and a \
     run with the worker built beside this program, or named by PDF_SANDBOX_WORKER, decodes it";

/// Why an image whose samples no PDF colour space can carry is not transcoded.
const NO_SPACE_FOR_ITS_SAMPLES: &str = "a JPEG 2000 image outside the JPX baseline is in a \
     colour space no PDF colour space restates for its samples: PIMA 7667's e-sRGB or e-sYCC, \
     whose components fall outside every range a Decode array can map into CalRGB, Lab or an \
     ICC profile, or a ColorSpace this reader does not read. A Flate copy states its samples \
     under a ColorSpace, and none would be this image's";

/// Why an image whose dictionary and codestream disagree is not transcoded.
const NOT_THE_DICTIONARY_S_IMAGE: &str = "a JPEG 2000 image outside the JPX baseline is not the \
     image its dictionary describes: its Width or Height is not a positive integer, its \
     codestream states other dimensions, or an opacity channel the dictionary reads from it is \
     not there. ISO 32000-2 \u{a7}7.4.9 has the image's dimensions and channels from both, and a \
     Flate copy would state one of two disagreeing descriptions";

/// Why an image the decode refused for any other reason is not transcoded.
const NOT_DECODED: &str = "a JPEG 2000 image outside the JPX baseline was not decoded to \
     samples this conversion can write: the decode reported a depth or a filter this reader \
     does not unpack, so there is nothing a Flate copy could be built from";

/// Why a component deeper than sixteen bits is not written back when the image has a number of
/// colour channels no JP2 file names.
const DEEP_WITHOUT_A_JP2_SPACE: &str = "a JPEG 2000 image outside the JPX baseline has a component \
     deeper than sixteen bits, which no Flate field holds, and a number of colour channels other \
     than one or three. The tree's JP2 writer names a greyscale or an sRGB space, and a \
     four-channel space is one a JPX file states, as the CMYK that JPX enumerates and JPX \
     baseline does not, or by an ICC profile";

/// Why the lossless writer refused the samples of a deep image.
const NOT_WRITTEN_AS_JPEG_2000: &str = "a JPEG 2000 image outside the JPX baseline has a component \
     deeper than sixteen bits and the tree's lossless JPEG 2000 writer did not take its samples, \
     so there is no file to put in the Flate copy's place";

/// Why the lossless writer refused a deep image because a component's depth is outside the range
/// it writes.
const NOT_WRITTEN_DEPTH: &str = "a JPEG 2000 image outside the JPX baseline has a component \
     deeper than sixteen bits and a depth the tree's lossless JPEG 2000 writer does not write, \
     so there is no file to put in the Flate copy's place";

/// Why the lossless writer refused a deep image because its decoded samples do not fit the grid
/// or the depth they were stated at.
const NOT_WRITTEN_SAMPLES: &str = "a JPEG 2000 image outside the JPX baseline has a component \
     deeper than sixteen bits whose decoded samples do not fit the grid and depths the tree's \
     lossless JPEG 2000 writer was given, so there is no file to put in the Flate copy's place";

/// Why an image whose component count contradicts its colour space is not transcoded.
const COMPONENTS_DISAGREE: &str = "a JPEG 2000 image outside the JPX baseline decodes to a \
     number of colour channels its stated ColorSpace does not have, which ISO 32000-2 \
     \u{a7}7.4.9 requires to match; a Flate copy would state samples the space cannot read";

/// Why the transcoded stream was not written.
const NOT_PROVED: &str = "a JPEG 2000 image was transcoded on a copy and the copy did not decode \
     back to the samples it was built from, so it is refused rather than written. \
     doc/adr/0973's rule: a rewrite promises only what it has placed";

/// Why no image was transcoded.
const NOTHING_TO_TRANSCODE: &str = "no failed requirement named a JPXDecode image this remedy \
     could transcode";

/// One image this conversion transcoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscodedImage {
    /// The image `XObject`.
    pub at: ObjectId,
    /// Each component's depth in the codestream.
    pub depths: Vec<u8>,
    /// The filter the image is written under: `FlateDecode`, or `JPXDecode` where a component is
    /// deeper than sixteen bits (ADR 2484).
    pub filter: &'static str,
    /// The `/BitsPerComponent` written; under `JPXDecode`, which states none (Table 87), the
    /// depth every colour channel of the file has.
    pub bits: u8,
    /// The stream's length under `JPXDecode`.
    pub before: usize,
    /// The stream's length under `FlateDecode`.
    pub after: usize,
    /// The soft-mask image created from the codestream's opacity channel, where Table 87's
    /// `/SMaskInData` said it carried one (ADR 1412).
    pub soft_mask: Option<ObjectId>,
    /// Whether the producer's codestream was kept byte for byte and only given the JP2 file
    /// structure §7.4.9 expects, nothing decoded into the file (ADR 2695).
    pub codestream_kept: bool,
}

impl TranscodedImage {
    /// One transcoded image as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(vec![
            (
                "object".to_owned(),
                Value::text(format!("{} {}", self.at.number, self.at.generation)),
            ),
            (
                "depths".to_owned(),
                Value::Array(
                    self.depths
                        .iter()
                        .map(|depth| Value::count(usize::from(*depth)))
                        .collect(),
                ),
            ),
            ("filter".to_owned(), Value::text(self.filter)),
            (
                "bits_per_component".to_owned(),
                Value::count(usize::from(self.bits)),
            ),
            ("bytes_before".to_owned(), Value::count(self.before)),
            ("bytes_after".to_owned(), Value::count(self.after)),
            (
                "soft_mask".to_owned(),
                self.soft_mask.map_or(Value::Null, |mask| {
                    Value::text(format!("{} {}", mask.number, mask.generation))
                }),
            ),
            (
                "codestream_kept".to_owned(),
                Value::Bool(self.codestream_kept),
            ),
        ])
    }
}

/// The images whose stream is replaced, and what each became.
#[derive(Debug, Default)]
pub(super) struct Transcodes {
    /// The new stream object, by the image `XObject` the finding named.
    pub(super) at: BTreeMap<ObjectId, Object>,
    /// One row per image, for the report.
    pub(super) rows: Vec<TranscodedImage>,
    /// The soft-mask images the opacity channels became, by the number each was given.
    pub(super) written: BTreeMap<ObjectId, Object>,
}

/// Every `JPXDecode` image one of the requirements in `answered` named, transcoded.
///
/// `answered` is the members of [`SITES`] that failed and that the plan answers with `preserve`.
/// The population is the validator's findings, so the images this touches are the ones those
/// requirements reported; one that cannot be transcoded refuses the site with its own sentence,
/// because a conversion that transcoded the others would still fail the requirement.
///
/// **The images are every distinct place the requirements failed at**,
/// [`super::sites::places_failed`]'s, and not the thirty-two [`Outcome::Failed`] keeps
/// (`doc/adr/2616`); the samples they decode to together are bounded by
/// [`MAX_TRANSCODED_SAMPLES`].
///
/// # Errors
///
/// [`Because`] naming the shape that stopped it.
pub(super) fn prepare(
    document: &Document,
    input: &pdf_archive::Report,
    spare: &mut super::prepare::Spare,
    answered: &[&str],
) -> Result<Transcodes, Because> {
    let mut out = Transcodes::default();
    let mut decoded = 0_u64;
    for judgement in input.failures() {
        if !answered.contains(&judgement.id) {
            continue;
        }
        if !matches!(judgement.outcome, Outcome::Failed { .. }) {
            continue;
        }
        for place in super::sites::places_failed(judgement)? {
            let id = place.object.ok_or(Because::NotBuiltYet(NO_IMAGE_OBJECT))?;
            if out.at.contains_key(&id) {
                continue;
            }
            let transcoded = transcode(document, id, spare)?;
            decoded = with_samples(decoded, transcoded.samples)?;
            out.at.insert(id, transcoded.stream);
            out.rows.push(transcoded.row);
            if let Some((at, mask)) = transcoded.soft_mask {
                out.written.insert(at, mask);
            }
        }
    }
    if out.at.is_empty() {
        return Err(Because::NotBuiltYet(NOTHING_TO_TRANSCODE));
    }
    Ok(out)
}

/// What one image became: its replacement stream, its report row, and the soft-mask image its
/// opacity channel became, with the number it was given, where it carried one.
struct Transcoded {
    /// The replacement image stream, proved.
    stream: Object,
    /// The report row.
    row: TranscodedImage,
    /// The soft-mask image object and its number.
    soft_mask: Option<(ObjectId, Object)>,
    /// How many samples the image decoded to, counted against [`MAX_TRANSCODED_SAMPLES`].
    samples: u64,
}

/// One image's replacement stream, proved, its report row, and the soft-mask image its opacity
/// channel became where it carried one.
fn transcode(
    document: &Document,
    id: ObjectId,
    spare: &mut super::prepare::Spare,
) -> Result<Transcoded, Because> {
    let Object::Stream(stream) = document.get(id) else {
        return Err(Because::NotBuiltYet(NO_IMAGE_OBJECT));
    };
    let samples = admitted_samples(document, &stream)?;
    if let Some(kept) = given_its_file_structure(document, id, &stream, &samples) {
        return Ok(kept);
    }
    if samples.precision > 16 {
        return written_as_jpeg_2000(document, id, &stream, &samples);
    }
    let dict = &stream.dict;
    let soft_mask = soft_mask_for(document, dict, &samples, spare)?;
    let (bits, data, decode) = laid_out(&samples);
    let encoded = pdf_syntax::serialize::flate_encode(&data, COMPRESSION_LEVEL)
        .ok_or(Because::NotBuiltYet(NOT_PROVED))?;
    let mut written = dict.clone();
    written.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    written.remove("DecodeParms");
    // Table 87 makes the entry meaningless for any filter but `JPXDecode`; what it said is now
    // the soft-mask image below, where it said anything.
    written.remove("SMaskInData");
    if let Some((at, _)) = &soft_mask {
        written.insert(Name::new(&b"SMask"[..]), Object::Reference(*at));
    }
    written.insert(
        Name::new(&b"BitsPerComponent"[..]),
        Object::Integer(i64::from(bits)),
    );
    if let Some(decode) = decode {
        written.insert(
            Name::new(&b"Decode"[..]),
            Object::Array(
                decode
                    .into_iter()
                    .map(|value| Object::Real(f64::from(value)))
                    .collect(),
            ),
        );
    }
    written.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(encoded.len()).unwrap_or(i64::MAX)),
    );
    let replacement = Stream {
        dict: written,
        data: encoded.into(),
        decryption_failed: false,
    };
    if document
        .decoded_stream_data(&replacement)
        .is_none_or(|back| !holds_the_samples(&back, bits, &samples))
    {
        return Err(Because::NotBuiltYet(NOT_PROVED));
    }
    let row = TranscodedImage {
        at: id,
        depths: samples.depths.clone(),
        filter: "FlateDecode",
        bits,
        before: stream.data.len(),
        after: replacement.data.len(),
        soft_mask: soft_mask.as_ref().map(|(at, _)| *at),
        codestream_kept: false,
    };
    Ok(Transcoded {
        stream: Object::Stream(Arc::new(replacement)),
        row,
        soft_mask,
        samples: sample_count(&samples),
    })
}

/// A bare codestream given the JP2 file structure ISO 32000-2 §7.4.9 has the filter "expect to
/// read a full JPX file structure", and kept byte for byte inside it, where that alone brings the
/// data into the JPX baseline (ADR 2695).
///
/// A codestream with no boxes around it fails ITU-T T.801 M.9.2 for being no JPX file at all,
/// and its own `SIZ` states every field a JP2 header needs; the colour specification box is the
/// one it does not, and §7.4.9 has the dictionary's stated `/ColorSpace` override whatever that
/// box enumerates, so it enumerates the space JP2 has for the channel count and decides nothing a
/// reader draws. Only the stream's `/Length` changes. Nothing is decoded into the file, so neither
/// of ADR 1400's two costs is paid: the file grows by its boxes alone, and the archive's picture
/// is the producer's codestream, which any decoder may read again.
///
/// `None` sends the image to the transcode, which answers every shape this does not: data that is
/// already a file, a codestream needing ISO/IEC 15444-2's extensions (`pdf_jpx_write::around`
/// refuses it), colour channels of different depths or a count JP2 does not enumerate, an opacity
/// channel, and a file that does not decode back to the source's samples.
fn given_its_file_structure(
    document: &Document,
    id: ObjectId,
    stream: &Stream,
    samples: &JpxSamples,
) -> Option<Transcoded> {
    if !pdf_jpx_write::is_bare_codestream(&stream.data) || samples.opacity.is_some() {
        return None;
    }
    let opacity_stated = document
        .get_key(&stream.dict, "SMaskInData")
        .as_integral()
        .is_some_and(|code| code != 0);
    if opacity_stated {
        return None;
    }
    let colour = match samples.components {
        1 => Colour::Greyscale,
        3 => Colour::Srgb,
        _ => return None,
    };
    let file = pdf_jpx_write::around(&stream.data, colour).ok()?;
    let mut written = stream.dict.clone();
    written.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(file.len()).unwrap_or(i64::MAX)),
    );
    let replacement = Stream {
        dict: written,
        data: file.into(),
        decryption_failed: false,
    };
    let depth = samples.depths.first().copied().unwrap_or(1);
    if !reads_back_as(document, &replacement, samples, depth) {
        return None;
    }
    let row = TranscodedImage {
        at: id,
        depths: samples.depths.clone(),
        filter: "JPXDecode",
        bits: depth,
        before: stream.data.len(),
        after: replacement.data.len(),
        soft_mask: None,
        codestream_kept: true,
    };
    Some(Transcoded {
        stream: Object::Stream(Arc::new(replacement)),
        row,
        soft_mask: None,
        samples: sample_count(samples),
    })
}

/// The samples decoded so far, `decoded`, with one more image's `samples` added.
///
/// # Errors
///
/// [`SAMPLES_OVER_BUDGET`] where the sum passes [`MAX_TRANSCODED_SAMPLES`].
fn with_samples(decoded: u64, samples: u64) -> Result<u64, Because> {
    let decoded = decoded.saturating_add(samples);
    if decoded > MAX_TRANSCODED_SAMPLES {
        return Err(Because::NotBuiltYet(SAMPLES_OVER_BUDGET));
    }
    Ok(decoded)
}

/// How many samples one decoded image holds: its width, its height and its components.
fn sample_count(samples: &JpxSamples) -> u64 {
    let components = u64::try_from(samples.components).unwrap_or(u64::MAX);
    u64::from(samples.width)
        .saturating_mul(u64::from(samples.height))
        .saturating_mul(components)
}

/// The sentence a decode the codec did not complete is refused by, one for each reason the decode
/// gives, as the removal's own decode of the same images is (ADR 2293); PIMA 7667's encodings are
/// ADR 2292's.
///
/// The budget's and the decoder's are one: `pdf_sandbox` reports either in its own words, and both
/// mean the image was not had whole. A worker that was never reached is neither, and says so
/// (ADR 2609). A colour space no PDF space restates is no question of resolution, and neither is
/// a dictionary its codestream contradicts.
fn not_decoded(error: &ImageError) -> &'static str {
    match error {
        ImageError::DecoderUnreachable { .. } => DECODER_NOT_REACHED,
        ImageError::Sandboxed { .. } | ImageError::TooLarge { .. } => NOT_DECODED_WHOLE,
        ImageError::UnsupportedColourSpace { .. } => NO_SPACE_FOR_ITS_SAMPLES,
        ImageError::Malformed { .. } => NOT_THE_DICTIONARY_S_IMAGE,
        _ => NOT_DECODED,
    }
}

/// The image's samples, decoded whole, where every refusal this remedy states has been asked of
/// its dictionary and of what the codec returned.
fn admitted_samples(document: &Document, stream: &Stream) -> Result<JpxSamples, Because> {
    let dict = &stream.dict;
    if stream.decryption_failed
        || !document.get_key(dict, "F").is_null()
        || !super::jpeg2000::only_jpx(document, dict)
    {
        return Err(Because::NotBuiltYet(NOT_THE_DATA));
    }
    let mask = document.get_key(dict, "ImageMask") == Object::Boolean(true);
    let stated = !document.get_key(dict, "ColorSpace").is_null();
    if !stated && !mask {
        return Err(Because::NotBuiltYet(THE_DATA_STATES_THE_COLOUR));
    }
    let opacity_stated = document
        .get_key(dict, "SMaskInData")
        .as_integral()
        .is_some_and(|code| code != 0);
    if opacity_stated && !document.get_key(dict, "SMask").is_null() {
        return Err(Because::NotBuiltYet(TWO_SOFT_MASKS));
    }
    if opacity_stated && mask {
        return Err(Because::NotBuiltYet(OPACITY_OVER_A_STENCIL));
    }
    let samples = pdf_model::image::jpx_samples(
        document,
        dict,
        &Dictionary::new(),
        (&stream.data, ORDINARY_JPX_SAMPLES),
    )
    .map_err(|error| Because::NotBuiltYet(not_decoded(&error)))?;
    let expected = if mask {
        Some(1)
    } else {
        pdf_model::colour::ColourSpace::parse(
            document,
            &document.get_key(dict, "ColorSpace"),
            &Dictionary::new(),
        )
        .map(|space| space.components())
    };
    if expected != Some(samples.components) || (mask && samples.depths.as_slice() != [1]) {
        return Err(Because::NotBuiltYet(COMPONENTS_DISAGREE));
    }
    Ok(samples)
}

/// An image with a component deeper than sixteen bits, written again as a JP2 file under
/// `JPXDecode` and proved (ADR 2484).
///
/// The widest channel, the opacity channel's included, sizes every sample's field, and a field
/// past sixteen bits is the three-byte one only a JPEG 2000 writer reads (ADR 2470). The
/// dictionary is the producer's with a new `/Length`: the filter, the stated `/ColorSpace` that
/// §7.4.9 has govern the file's own specifications, and `/SMaskInData`, whose channel is inside
/// the file, all stand. The one entry that may change is `/Decode`, widened where the colour
/// components were of different depths and are now written at the widest.
fn written_as_jpeg_2000(
    document: &Document,
    id: ObjectId,
    stream: &Stream,
    samples: &JpxSamples,
) -> Result<Transcoded, Because> {
    let colour = match samples.components {
        1 => Colour::Greyscale,
        3 => Colour::Srgb,
        _ => return Err(Because::NotBuiltYet(DEEP_WITHOUT_A_JP2_SPACE)),
    };
    let depth = samples.depths.iter().copied().max().unwrap_or(1);
    let field = pdf_sandbox::Raster::field_bytes(samples.precision);
    let planes: Vec<Vec<u64>> = (0..samples.components)
        .map(|index| channel(&samples.colour, index, samples.components, field))
        .collect();
    let opacity = samples
        .opacity
        .as_deref()
        .map(|alpha| channel(alpha, 0, 1, field));
    let colour_planes: Vec<Plane<'_>> = planes
        .iter()
        .map(|plane| Plane {
            depth,
            samples: plane,
        })
        .collect();
    // Channel type 1, whatever `/SMaskInData` says. The decoder this tree reads with takes a
    // channel of type 1 as the opacity channel and a channel of type 2 (I.5.3.6's premultiplied
    // opacity) as no opacity at all, so the data that reached this function carried type 1, and
    // type 1 is what the proof below can read back. `/SMaskInData`, which Table 87 gives the
    // premultiplication and which stays as the producer wrote it, is what states it.
    let opacity_plane = opacity.as_ref().map(|plane| {
        (
            Plane {
                depth: samples.opacity_depth,
                samples: plane,
            },
            Opacity::Plain,
        )
    });
    let file = pdf_jpx_write::jp2(
        (samples.width, samples.height),
        colour,
        &colour_planes,
        opacity_plane,
    )
    .map_err(|error| Because::NotBuiltYet(not_written(&error)))?;
    let mut written = stream.dict.clone();
    if samples.depths.iter().any(|each| *each != depth) {
        let decode: Vec<f32> = samples
            .decode
            .iter()
            .zip(&samples.depths)
            .flat_map(|(pair, own)| {
                pdf_transform::redact::widened_decode(&[*pair], *own, usize::from(depth))
            })
            .collect();
        written.insert(
            Name::new(&b"Decode"[..]),
            Object::Array(
                decode
                    .into_iter()
                    .map(|value| Object::Real(f64::from(value)))
                    .collect(),
            ),
        );
    }
    written.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(file.len()).unwrap_or(i64::MAX)),
    );
    let replacement = Stream {
        dict: written,
        data: file.into(),
        decryption_failed: false,
    };
    if !reads_back_as(document, &replacement, samples, depth) {
        return Err(Because::NotBuiltYet(NOT_PROVED));
    }
    let row = TranscodedImage {
        at: id,
        depths: samples.depths.clone(),
        filter: "JPXDecode",
        bits: depth,
        before: stream.data.len(),
        after: replacement.data.len(),
        soft_mask: None,
        codestream_kept: false,
    };
    Ok(Transcoded {
        stream: Object::Stream(Arc::new(replacement)),
        row,
        soft_mask: None,
        samples: sample_count(samples),
    })
}

/// The sentence for the writer's own refusal of a deep image's samples: which of its checks the
/// samples failed.
fn not_written(error: &pdf_jpx_write::Error) -> &'static str {
    use pdf_jpx_write::Error;
    match error {
        Error::Depth { .. } => NOT_WRITTEN_DEPTH,
        Error::Samples { .. } | Error::Sample { .. } => NOT_WRITTEN_SAMPLES,
        _ => NOT_WRITTEN_AS_JPEG_2000,
    }
}

/// Whether the written file decodes to the integers it was built from: every colour channel at
/// `depth`, the opacity channel at its own, the grid and the premultiplication as they were.
fn reads_back_as(
    document: &Document,
    replacement: &Stream,
    samples: &JpxSamples,
    depth: u8,
) -> bool {
    pdf_model::image::jpx_samples(
        document,
        &replacement.dict,
        &Dictionary::new(),
        (&replacement.data, ORDINARY_JPX_SAMPLES),
    )
    .is_ok_and(|back| {
        (back.width, back.height, back.components, back.precision)
            == (
                samples.width,
                samples.height,
                samples.components,
                samples.precision,
            )
            && back.depths == vec![depth; samples.components]
            && back.colour == samples.colour
            && back.opacity == samples.opacity
            && (back.opacity.is_none() || back.opacity_depth == samples.opacity_depth)
            && back.premultiplied == samples.premultiplied
    })
}

/// One channel of interleaved samples as integers: `count` channels to a pixel, each in a
/// big-endian field of `field` bytes, which is how the decoder delivers them
/// ([`JpxSamples::colour`]).
fn channel(data: &[u8], index: usize, count: usize, field: usize) -> Vec<u64> {
    let pixel = count.saturating_mul(field);
    let from = index.saturating_mul(field);
    data.chunks_exact(pixel.max(1))
        .filter_map(|pixel| pixel.get(from..from.saturating_add(field)))
        .map(whole)
        .collect()
}

/// The soft-mask image Table 87 has a processor create from the codestream's opacity channel,
/// with the object number it takes, or `None` where the samples carry no opacity (ADR 1412).
fn soft_mask_for(
    document: &Document,
    dict: &Dictionary,
    samples: &JpxSamples,
    spare: &mut super::prepare::Spare,
) -> Result<Option<(ObjectId, Object)>, Because> {
    Ok(match samples.opacity.as_deref() {
        Some(opacity) => {
            let matte = if samples.premultiplied {
                Some(zero_sample_matte(document, dict, samples)?)
            } else {
                None
            };
            let at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_NUMBER_FOR_THE_MASK))?;
            Some((at, soft_mask_image(document, samples, opacity, matte)?))
        }
        None => None,
    })
}

/// §11.6.5.2's `/Matte` for Table 87's code 2: the value a zero sample has in each component.
///
/// The pre-blending formula is `c′ = m + α × (c − m)`, computed "using actual colour component
/// values, with the effects of the Filter and Decode transformations already performed". Code 2
/// multiplied the *samples* (§7.4.9), and §8.9.5.2's map takes a sample `s` to
/// `Dmin + s × (Dmax − Dmin)`, so the multiplied sample's value is `Dmin + α × (c − Dmin)`: the
/// matte is each component's `Dmin`, which is zero under every device space's default `/Decode`.
/// Table 144 requires the matte's numbers to be "valid colour components in that colour space", so
/// a `/Decode` starting outside the space's range, and an `Indexed` space whose indices no opacity
/// can have multiplied, are refused.
fn zero_sample_matte(
    document: &Document,
    dict: &Dictionary,
    samples: &JpxSamples,
) -> Result<Vec<f32>, Because> {
    let space = pdf_model::colour::ColourSpace::parse(
        document,
        &document.get_key(dict, "ColorSpace"),
        &Dictionary::new(),
    )
    .ok_or(Because::NotBuiltYet(PREMULTIPLIED_INDICES))?;
    let matte: Vec<f32> = samples.decode.iter().map(|(least, _)| *least).collect();
    let valid = matte.iter().enumerate().all(|(component, value)| {
        let (low, high) = space.component_range(component);
        (low..=high).contains(value)
    });
    if matches!(space, pdf_model::colour::ColourSpace::Indexed { .. })
        || matte.len() != samples.components
        || !valid
    {
        return Err(Because::NotBuiltYet(PREMULTIPLIED_INDICES));
    }
    Ok(matte)
}

/// The soft-mask image Table 87 has a processor create from the codestream's opacity channel,
/// written under `FlateDecode` and proved.
///
/// Table 143's restrictions are what it states: `/Subtype /Image`, `/ColorSpace /DeviceGray`,
/// and a `/BitsPerComponent` — the opacity channel's own depth where Table 87 can state it, the
/// field of the widest channel otherwise with `/Decode` widened, as [`laid_out`] decides for the
/// colour. `/Width` and `/Height` are the parent's, which Table 143 requires where a `/Matte` is
/// present and which the channel has in any case.
fn soft_mask_image(
    document: &Document,
    samples: &JpxSamples,
    opacity: &[u8],
    matte: Option<Vec<f32>>,
) -> Result<Object, Because> {
    let plane = JpxSamples {
        components: 1,
        depths: vec![samples.opacity_depth],
        colour: opacity.to_vec(),
        opacity: None,
        premultiplied: false,
        decode: vec![(0.0, 1.0)],
        ..samples.clone()
    };
    let (bits, data, decode) = laid_out(&plane);
    let encoded = pdf_syntax::serialize::flate_encode(&data, COMPRESSION_LEVEL)
        .ok_or(Because::NotBuiltYet(NOT_PROVED))?;
    let mut dict = Dictionary::new();
    let name = |text: &[u8]| Object::Name(Name::new(text));
    dict.insert(Name::new(&b"Type"[..]), name(b"XObject"));
    dict.insert(Name::new(&b"Subtype"[..]), name(b"Image"));
    dict.insert(
        Name::new(&b"Width"[..]),
        Object::Integer(i64::from(samples.width)),
    );
    dict.insert(
        Name::new(&b"Height"[..]),
        Object::Integer(i64::from(samples.height)),
    );
    dict.insert(Name::new(&b"ColorSpace"[..]), name(b"DeviceGray"));
    dict.insert(
        Name::new(&b"BitsPerComponent"[..]),
        Object::Integer(i64::from(bits)),
    );
    dict.insert(Name::new(&b"Filter"[..]), name(b"FlateDecode"));
    let reals = |values: Vec<f32>| {
        Object::Array(
            values
                .into_iter()
                .map(|value| Object::Real(f64::from(value)))
                .collect(),
        )
    };
    if let Some(decode) = decode {
        dict.insert(Name::new(&b"Decode"[..]), reals(decode));
    }
    if let Some(matte) = matte {
        dict.insert(Name::new(&b"Matte"[..]), reals(matte));
    }
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(encoded.len()).unwrap_or(i64::MAX)),
    );
    let written = Stream {
        dict,
        data: encoded.into(),
        decryption_failed: false,
    };
    if document
        .decoded_stream_data(&written)
        .is_none_or(|back| !holds_the_samples(&back, bits, &plane))
    {
        return Err(Because::NotBuiltYet(NOT_PROVED));
    }
    Ok(Object::Stream(Arc::new(written)))
}

/// The depth to write, the samples laid out at it, and the `/Decode` array to state where the
/// dictionary's own no longer describes them.
///
/// One depth Table 87 can state — 1, 2, 4, 8 or 16 — is written as it is, each row packed to a
/// byte boundary as §8.9.5.2 lays samples out, and the dictionary's `/Decode` still describes
/// them. Anything else goes in the field the widest of *these* channels needs, eight bits or
/// sixteen, with each component's pair widened from its own depth.
///
/// The field the samples arrive in is [`JpxSamples::precision`]'s, the widest channel's of the
/// whole codestream, and that channel may be one that is not here: an opacity channel deeper than
/// the colour, or a colour deeper than the opacity. The entry written is ISO 32000-2 §8.9.5.1
/// Table 87's `/BitsPerComponent` for these samples alone, so they are taken out of the wider
/// field first ([`narrowed`], ADR 10508).
fn laid_out(samples: &JpxSamples) -> (u8, Vec<u8>, Option<Vec<f32>>) {
    let widest = samples.depths.iter().copied().max().unwrap_or(8);
    let bits: u8 = if widest > 8 { 16 } else { 8 };
    let colour = narrowed(
        &samples.colour,
        field_of(samples.precision),
        field_of(widest),
    );
    let depth = samples.depths.first().copied().unwrap_or(8);
    let uniform = samples.depths.iter().all(|each| *each == depth);
    if uniform && matches!(depth, 8 | 16) {
        return (depth, colour, None);
    }
    if uniform && matches!(depth, 1 | 2 | 4) {
        return (depth, packed(samples, &colour, depth), None);
    }
    let decode = samples
        .decode
        .iter()
        .zip(&samples.depths)
        .flat_map(|(pair, own)| {
            pdf_transform::redact::widened_decode(&[*pair], *own, usize::from(bits))
        })
        .collect();
    (bits, colour, Some(decode))
}

/// The bytes the decoder gives each sample where the widest channel is `precision` bits deep
/// ([`pdf_sandbox::Raster::field_bytes`]'s rule).
fn field_of(precision: u8) -> usize {
    usize::from(precision.div_ceil(8)).max(1)
}

/// Samples in big-endian fields of `from` bytes, in fields of `to`. The bytes left out are the
/// high ones, zero in every sample whose depth fits `to`; [`holds_the_samples`] is what proves it.
fn narrowed(samples: &[u8], from: usize, to: usize) -> Vec<u8> {
    if from <= to {
        return samples.to_vec();
    }
    samples
        .chunks_exact(from)
        .filter_map(|field| field.get(from.saturating_sub(to)..))
        .flatten()
        .copied()
        .collect()
}

/// Whether `written`, read as ISO 32000-2 §8.9.5.2 lays samples of `bits` bits out — each row
/// padded to a byte boundary — holds exactly the integers the codestream decoded to.
///
/// The question is asked of the source's samples and not of the bytes that were deflated: those
/// come back from their own filter whatever they mean, and a picture laid out at the wrong depth
/// comes back as well as a right one (ADR 10508).
fn holds_the_samples(written: &[u8], bits: u8, samples: &JpxSamples) -> bool {
    let field = field_of(samples.precision);
    let depth = usize::from(bits);
    let per_row = usize::try_from(samples.width)
        .unwrap_or(0)
        .saturating_mul(samples.components);
    let row_bytes = per_row.saturating_mul(depth).div_ceil(8);
    let rows = usize::try_from(samples.height).unwrap_or(0);
    if per_row == 0
        || depth == 0
        || samples.colour.len() != per_row.saturating_mul(rows).saturating_mul(field)
        || written.len() != row_bytes.saturating_mul(rows)
    {
        return false;
    }
    let source = samples.colour.chunks_exact(per_row.saturating_mul(field));
    written
        .chunks_exact(row_bytes)
        .zip(source)
        .all(|(row, line)| {
            line.chunks_exact(field)
                .enumerate()
                .all(|(index, sample)| sample_at(row, index, depth) == whole(sample))
        })
}

/// The sample `index` of a row of samples `depth` bits deep, at most sixteen, high bit first.
fn sample_at(row: &[u8], index: usize, depth: usize) -> u64 {
    let bit = index.saturating_mul(depth);
    let end = bit.saturating_add(depth);
    let bytes = row.get(bit / 8..end.div_ceil(8)).unwrap_or_default();
    let below = (8usize.saturating_sub(end % 8)) % 8;
    let above = u32::try_from(64usize.saturating_sub(depth)).unwrap_or(0);
    (whole(bytes) >> below) & u64::MAX.checked_shr(above).unwrap_or(0)
}

/// A big-endian field as an integer.
fn whole(field: &[u8]) -> u64 {
    field
        .iter()
        .fold(0u64, |value, byte| (value << 8) | u64::from(*byte))
}

/// One-byte samples of `depth` bits packed high bit first, each of `samples`' rows to a byte
/// boundary.
fn packed(samples: &JpxSamples, colour: &[u8], depth: u8) -> Vec<u8> {
    let per_row = usize::try_from(samples.width)
        .unwrap_or(0)
        .saturating_mul(samples.components);
    let row_bytes = per_row.saturating_mul(usize::from(depth)).div_ceil(8);
    let rows = usize::try_from(samples.height).unwrap_or(0);
    let mut out = vec![0u8; row_bytes.saturating_mul(rows)];
    if per_row == 0 {
        return out;
    }
    let mask = u8::MAX >> 8u8.saturating_sub(depth);
    for (row, line) in colour.chunks_exact(per_row).enumerate() {
        for (index, sample) in line.iter().enumerate() {
            let bit = index.saturating_mul(usize::from(depth));
            let shift = 8usize
                .saturating_sub(usize::from(depth))
                .saturating_sub(bit % 8);
            if let Some(cell) = out.get_mut(row.saturating_mul(row_bytes).saturating_add(bit / 8)) {
                *cell |= (sample & mask) << shift;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_model::image::JpxSpace;

    #[test]
    fn the_images_decode_to_the_sample_budget_and_no_further() {
        let short = MAX_TRANSCODED_SAMPLES.saturating_sub(ORDINARY_JPX_SAMPLES);
        assert_eq!(
            with_samples(short, ORDINARY_JPX_SAMPLES),
            Ok(MAX_TRANSCODED_SAMPLES)
        );
        assert_eq!(
            with_samples(MAX_TRANSCODED_SAMPLES, 1),
            Err(Because::NotBuiltYet(SAMPLES_OVER_BUDGET))
        );
        assert_eq!(
            with_samples(u64::MAX, u64::MAX),
            Err(Because::NotBuiltYet(SAMPLES_OVER_BUDGET)),
            "a sum past the integer is past the budget too"
        );
    }

    /// Samples as the decoder delivers them, one byte each at eight bits and fewer.
    fn samples(width: u32, depths: &[u8], colour: Vec<u8>) -> JpxSamples {
        JpxSamples {
            width,
            height: 1,
            components: depths.len(),
            precision: depths.iter().copied().max().unwrap_or(8),
            depths: depths.to_vec(),
            opacity_depth: 0,
            colour,
            opacity: None,
            premultiplied: false,
            space: JpxSpace::Stated,
            decode: vec![(0.0, 1.0); depths.len()],
        }
    }

    /// A worker never reached is refused in its own sentence, and a reached worker's refusal —
    /// a budget or the decoder's — keeps the budget's (ADR 2609).
    #[test]
    fn an_unreached_worker_is_not_a_budget() {
        let unreached = ImageError::DecoderUnreachable {
            detail: "starting the sandbox worker failed".to_owned(),
        };
        assert_eq!(not_decoded(&unreached), DECODER_NOT_REACHED);
        let stopped = ImageError::Sandboxed {
            detail: "the sandbox worker stopped without answering (killed)".to_owned(),
        };
        assert_eq!(not_decoded(&stopped), NOT_DECODED_WHOLE);
        assert!(NOT_DECODED_WHOLE.contains("budget"));
        assert!(!DECODER_NOT_REACHED.contains("budget"));
    }

    /// One depth Table 87 states is written at that depth, packed high bit first, and the
    /// dictionary's `/Decode` still describes it.
    #[test]
    fn a_depth_table_87_states_is_packed_as_it_is() {
        let (bits, data, decode) = laid_out(&samples(10, &[1], vec![1, 0, 1, 1, 0, 0, 0, 0, 1, 1]));
        assert_eq!((bits, decode), (1, None));
        assert_eq!(data, vec![0b1011_0000, 0b1100_0000]);

        let (bits, data, _) = laid_out(&samples(3, &[4], vec![0xF, 0x1, 0x8]));
        assert_eq!(bits, 4);
        assert_eq!(data, vec![0xF1, 0x80]);
    }

    /// The proof is of the integers under the depth stated, so a layout that is not theirs fails it:
    /// one left in the two-byte field a deeper opacity channel gave the samples, and one of the
    /// right length holding others.
    #[test]
    fn a_layout_that_is_not_the_samples_is_not_proved() {
        let mut deep = samples(2, &[8], vec![0, 7, 0, 9]);
        deep.precision = 16;
        assert!(holds_the_samples(&[7, 9], 8, &deep));
        assert!(!holds_the_samples(&[0, 7, 0, 9], 8, &deep));
        assert!(!holds_the_samples(&[0, 7], 8, &deep));
        assert!(!holds_the_samples(&[9, 7], 8, &deep));
    }

    /// Depths that differ, or one Table 87 cannot state, go in the widest's field, each pair
    /// widened from its own depth so that every integer keeps its value.
    #[test]
    fn other_depths_widen_each_decode_pair() {
        let (bits, data, decode) = laid_out(&samples(1, &[5, 8], vec![31, 255]));
        assert_eq!(bits, 8);
        assert_eq!(data, vec![31, 255]);
        let decode = decode.expect("the dictionary's pairs no longer describe the field");
        assert_eq!(decode.len(), 4);
        assert!((decode[1] - 255.0 / 31.0).abs() < 1e-4, "{decode:?}");
        assert!((decode[3] - 1.0).abs() < 1e-6, "{decode:?}");
    }

    /// A channel is read out of interleaved three-byte fields as the big-endian integers the
    /// decoder put there, one for each pixel.
    #[test]
    fn a_channel_is_read_out_of_its_field() {
        let data = [0, 0, 1, 0, 1, 0, 1, 0, 0, 2, 0, 0];
        assert_eq!(channel(&data, 0, 2, 3), vec![1, 0x01_0000]);
        assert_eq!(channel(&data, 1, 2, 3), vec![0x0100, 0x02_0000]);
        assert_eq!(
            channel(&data[..11], 0, 2, 3),
            vec![1],
            "a short pixel is dropped"
        );
    }
}
