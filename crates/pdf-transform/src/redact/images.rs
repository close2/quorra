//! Destroying an image `XObject`'s samples in the region, ISO 32000-2 §8.9.5, §8.9.6, §11.6.5.2
//! and §12.5.6.23.
//!
//! One planner per way an image's data is held: packed samples, a codec's output taken as a
//! filter, a `JPXDecode` codestream, and the `/SMask` and `/Mask` streams that hold the
//! picture's shape. Each plan is an [`super::ImageClear`] the page's writer then carries out;
//! this module decides what is cleared, whether the image is shared and must be copied, and
//! what is refused.

use pdf_model::colour::ColourSpace;
use pdf_model::image::ImageError;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId, Stream};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::forms::Slot;
use super::painting::named_operator;
use super::placements::bits;
use super::split::{Split, is_plain, is_plain_by_size, written_bytes};
use super::{
    Decoded, ImageClear, ImageLayout, OwnRaster, Role, Source, StatedMask, StatedMasks, Walk,
    clearing_work, decode_pairs, deep, held_once, matte_samples, narrow, positive_dim, row_stride,
    takes_any, widened_decode,
};

/// One image read to be cleared, and the placements it was cleared under.
pub(super) struct Read {
    id: ObjectId,
    /// Whether the page owns it, which decides whether its clears are a copy's.
    is_owned: bool,
    /// What the resources it was read in hold under `/ColorSpace`, which its own names resolve in.
    spaces: Object,
    /// Its clear and its masks', under the transform it was read at.
    clears: Vec<ImageClear>,
    /// The clears among the walk's of each placement, by [`bits`].
    placed: HashMap<[u32; 6], Range<usize>>,
}

/// Whether an image asks for "a smooth transition between adjacent sample values" (§8.9.5.3).
pub(super) fn asks_to_be_smoothed(document: &Document, image: &Dictionary) -> bool {
    document.get_key(image, "Interpolate") == Object::Boolean(true)
}

/// What one placement of an image asks: the place of its clears among the walk's, and the clears
/// themselves where they are not there yet.
type Asked = (Range<usize>, Option<Vec<ImageClear>>);

impl Walk<'_> {
    /// Clears an image `XObject` that meets the region at this placement, the `Do` at `at` drawing a
    /// copy where another placement loses other samples of it or none ([`super::placements`]).
    pub(super) fn clear_image(
        &mut self,
        name: &[u8],
        (entry, object): (&Object, &Object),
        at: (usize, usize),
    ) -> Result<(), String> {
        let Some((range, clears)) = self.clears_here(name, entry, object)? else {
            // The box round the picture meets a region and no sample of it does.
            if let Some(dict) = object.as_dict() {
                self.image_missed(entry, dict);
            }
            return Ok(());
        };
        self.images_cut = self.images_cut.saturating_add(1);
        let picture = clears
            .as_ref()
            .and_then(|clears| clears.first())
            .or_else(|| self.clears.get(range.start));
        let picture = picture.map(|clear| (clear.layout, clear.source.clone()));
        if let (Some((layout, source)), Some(stream)) = (picture, object.as_stream())
            && self.is_plain(entry.as_reference(), stream, (layout, &source))
        {
            let picture = (entry.as_reference(), &stream.dict);
            self.plain_picture_cut(self.unit_square(), picture);
        }
        let Some(id) = entry.as_reference() else {
            return Ok(());
        };
        let slot = self.image_placed(id, Some(range));
        let mut clears = clears.unwrap_or_default();
        if let Slot::Copy(copy) = slot {
            for clear in &mut clears {
                clear.private = true;
                match clear.role {
                    Role::Picture => clear.copy = Some(copy),
                    Role::SoftMask | Role::ExplicitMask => clear.of = Some((id, Some(copy))),
                }
            }
            let known = self
                .added_images
                .iter()
                .find(|(_, known, of)| (*known, *of) == (id, copy));
            let name = if let Some((name, _, _)) = known {
                name.clone()
            } else {
                let name = self.free_name("XObject", "RedactImage", |candidate| {
                    self.added_images
                        .iter()
                        .any(|(name, _, _)| name == candidate)
                });
                self.added_images.push((name.clone(), id, copy));
                name
            };
            self.edits.push((at.0, at.1, named_operator(&name, "Do")));
        }
        self.clears.extend(clears);
        Ok(())
    }

    /// Whether the picture `id`, the image `stream` whose samples are `source` in `layout`, shows no more
    /// than its own place. A picture is asked once however often it is drawn, and its samples are read
    /// only where its size does not answer.
    fn is_plain(
        &mut self,
        id: Option<ObjectId>,
        stream: &Stream,
        (layout, source): (ImageLayout, &Source),
    ) -> bool {
        if let Some(answer) = is_plain_by_size(layout) {
            return answer;
        }
        let key = id.map(|id| (id, layout.components));
        if let Some(answer) = key.and_then(|key| self.plain_images.get(&key)) {
            return *answer;
        }
        let answer = match source {
            Source::Filtered(samples) => is_plain(samples, layout),
            Source::Own(decoded) => is_plain(&decoded.samples, layout),
            Source::Packed => {
                let image = self.document.image_stream(stream);
                image.is_some_and(|image| is_plain(&image.data, layout))
            }
        };
        if let Some(key) = key {
            self.plain_images.insert(key, answer);
        }
        answer
    }

    /// Notes a placement of an image clear of every region, which shows all of it: the picture, and
    /// the masks that belong to it.
    pub(super) fn image_missed(&mut self, entry: &Object, dict: &Dictionary) {
        let Some(id) = entry.as_reference() else {
            return;
        };
        self.image_placed(id, None);
        let masks = ["SMask", "Mask"].map(|key| dict.get(key).and_then(Object::as_reference));
        for id in masks.into_iter().flatten().chain([id]) {
            self.missed_images.insert(id);
        }
    }

    /// The clears of the image `entry` at this placement: their place among the walk's, and the
    /// clears themselves where they are not there yet; `None` where no sample of the picture or of a
    /// mask of it is covered.
    ///
    /// A placement drawn like an earlier one shares its clears, and an image is read once and its
    /// clears placed again at each other transform, so what is read and cut is what the page draws
    /// differently. Both are charged to the walk's bound (ADR 10539).
    fn clears_here(
        &mut self,
        name: &[u8],
        entry: &Object,
        object: &Object,
    ) -> Result<Option<Asked>, String> {
        let from = self.clears.len();
        let Some(id) = entry.as_reference() else {
            // Refused there, by name.
            let clears = self.plan_image_clear(name, entry, object)?;
            return Ok(Some((from..from, Some(clears))));
        };
        let is_owned = self.owns(id, "XObject");
        let spaces = self.document.get_key(&self.resources, "ColorSpace");
        let place = bits(self.ctm);
        let known = self
            .images_read
            .iter()
            .position(|read| (read.id, read.is_owned) == (id, is_owned) && read.spaces == spaces);
        let read = known.and_then(|at| self.images_read.get(at));
        if let Some(range) = read.and_then(|read| read.placed.get(&place)) {
            return Ok(Some((range.clone(), None)));
        }
        // An image that holds a sample no codestream can state is asked about at each placement
        // ([`Self::no_unwritable_zero_kept`]).
        let again = read.filter(|read| {
            read.clears
                .iter()
                .all(|clear| clear.source.cleared_floor() == (None, None))
        });
        let mut clears = if let Some(read) = again {
            read.clears.clone()
        } else {
            self.image_readings = self.image_readings.saturating_add(1);
            let clears = self.plan_image_clear(name, entry, object)?;
            let samples = clears.iter().fold(0u64, |samples, clear| {
                samples.saturating_add(written_bytes(clear.layout))
            });
            self.charge_samples(samples)?;
            clears
        };
        let is_fixed = clears.iter().any(ImageClear::is_jpx);
        let mut is_spilled = false;
        let mut is_less_smooth = false;
        for clear in &mut clears {
            clear.ctm = self.ctm;
            // A written file is read back on the grid it was written on.
            if !self.reading_back {
                self.charge_samples(clearing_work(clear.layout, (clear.ctm, &clear.regions)))?;
                is_spilled |= clear.cut_samples(is_fixed);
            }
            if self.reading_back || clear.split != Split::NONE {
                let work = clearing_work(clear.written(), (clear.ctm, &clear.regions));
                self.charge_samples(work)?;
            }
            if clear.split != Split::NONE {
                // What is written is charged before it is made, as it is when it is read back.
                self.charge_samples(written_bytes(clear.written()))?;
                let image = self.document.value_of(clear.image_id);
                is_less_smooth |= image
                    .as_dict()
                    .is_some_and(|dict| asks_to_be_smoothed(self.document, dict));
            }
        }
        if !clears.iter().any(takes_any) {
            return Ok(None);
        }
        if is_spilled {
            self.left.spilled();
        }
        if is_less_smooth {
            self.left.less_smooth();
        }
        let range = from..from.saturating_add(clears.len());
        if let Some(read) = known.and_then(|at| self.images_read.get_mut(at)) {
            read.placed.insert(place, range.clone());
        } else {
            self.images_read.push(Read {
                id,
                is_owned,
                spaces,
                clears: clears.clone(),
                placed: HashMap::from([(place, range.clone())]),
            });
        }
        Ok(Some((range, Some(clears))))
    }

    /// Plans clearing an image `XObject` that meets the region (§12.5.6.23), or refuses by name.
    ///
    /// The clearing itself is deferred to [`super::cleared_image_samples`], because a page may draw one
    /// image twice and the destroyed samples are the union across its placements. What this does
    /// is prove the image *can* be cleared without trace — its layout is known, and if it is
    /// behind a codec that codec is one this build runs as a filter and whose output a
    /// `FlateDecode` stream carries losslessly — so the refusal is decided here, at the page. The
    /// answer is the picture's clear and one for each mask it names ([`Walk::stated_masks`]),
    /// because a mask is image data of its own.
    pub(super) fn plan_image_clear(
        &self,
        name: &[u8],
        entry: &Object,
        object: &Object,
    ) -> Result<Vec<ImageClear>, String> {
        let shown = String::from_utf8_lossy(name);
        let Some(image_id) = entry.as_reference() else {
            return Err(format!(
                "the image /{shown} is a direct object rather than an indirect reference this \
                 removal can replace; the page is refused"
            ));
        };
        let Some(stream) = object.as_stream() else {
            return Err(format!(
                "the image /{shown} is not a stream; the page is refused"
            ));
        };
        let private = !self.owns(image_id, "XObject");
        let image = self.document.image_stream(stream).ok_or_else(|| {
            format!("the image /{shown} did not decode to samples; the page is refused")
        })?;
        let codec = image.codec.clone();
        // §7.4.9 and §11.6.4.3: a non-zero `/SMaskInData` means the opacity came inside the
        // codestream, "the SMask entry shall not be present", and the embedded mask "shall
        // override any explicit or colour key mask specified by the image dictionary's Mask
        // entry". Such a picture's written dictionary names the opacity channel as its soft mask
        // and nothing else, so an entry it overrides is reached from nowhere and left behind.
        let opacity_in_data = codec.as_deref() == Some(&b"JPXDecode"[..])
            && self
                .document
                .integer_key(&stream.dict, "SMaskInData")
                .is_some_and(|code| code != 0);
        let masks = if opacity_in_data {
            StatedMasks::default()
        } else {
            self.stated_masks(&shown, stream)?
        };
        let mut picture = if let Some(codec) = &codec {
            self.plan_codec_clear(
                &shown,
                image_id,
                stream,
                (codec, &image.data),
                Role::Picture,
            )?
        } else {
            self.plan_packed_clear(&shown, image_id, stream, &image.data, Role::Picture)?
        };
        picture.private = private;
        if let Some(matte) = &masks.matte {
            picture.fill = self.matte_fill(&shown, stream, &picture, matte)?;
        }
        let mut clears = vec![picture];
        for mask in masks.stated {
            let mut clear = self.plan_mask_clear(&shown, &mask, private)?;
            clear.of = Some((image_id, None));
            clears.push(clear);
        }
        Ok(clears)
    }

    /// The sample a picture pre-blended with §11.6.5.2's matte colour takes where it is cleared,
    /// or the refusal by name where the matte does not describe the picture's components.
    ///
    /// Table 144's pre-blending is `c′ = m + α × (c − m)`, and a cleared soft mask states α = 0
    /// across the region, where the formula gives `c′ = m` whatever `c` was. So the picture's
    /// cleared samples are the matte, and the destroyed region is data the formula could have
    /// produced rather than a zero it could not: nothing of `c` survives in either image, and
    /// the two still describe one pre-blended picture (ADR 1333). The clause adds that the
    /// computation "shall use actual colour component values, with the effects of the Filter
    /// and Decode transformations already performed", so the matte is carried into samples by
    /// §8.9.5.2's map run backwards, component by component at each one's own depth.
    ///
    /// Every picture is written in the domain its dictionary states — a codec's output is its
    /// samples (Table 87), and a `JPXDecode` image's own integers are carried — so the matte,
    /// whose components are "valid colour components in that colour space" of the parent image
    /// (Table 144), is carried as the file stated it in every colour space (ADR 1371). An
    /// `Indexed` picture's matte is a colour of the base space, which no index is guaranteed to
    /// name, so its cleared indices stay the domain's zero: the region's opacity is zero either
    /// way, and §11.6.5.2 lets a reader choose any `c` there.
    fn matte_fill(
        &self,
        shown: &str,
        stream: &Stream,
        picture: &ImageClear,
        matte: &[f32],
    ) -> Result<Option<Vec<u32>>, String> {
        let refused = |why: &str| {
            format!(
                "§11.6.5.2: the image /{shown} is pre-blended with its soft mask's /Matte, and \
                 {why}; the page is refused"
            )
        };
        let space_entry = self.document.get_key(&stream.dict, "ColorSpace");
        let space = ColourSpace::parse(self.document, &space_entry, &self.resources);
        if matches!(space, Some(ColourSpace::Indexed { .. })) {
            return Ok(None);
        }
        let (pairs, depths) = match &picture.source {
            Source::Own(decoded) => (decoded.own.pairs.clone(), decoded.own.depths.clone()),
            Source::Packed | Source::Filtered(_) => {
                let space = space.ok_or_else(|| refused("its colour space cannot be read"))?;
                let bits = picture.layout.bits;
                let pairs = decode_pairs(self.document, &stream.dict, &space, bits);
                let depth = u8::try_from(bits).unwrap_or(u8::MAX);
                let depths = vec![depth; pairs.len()];
                (pairs, depths)
            }
        };
        matte_samples(matte, &pairs, &depths)
            .map(Some)
            .ok_or_else(|| refused("the matte does not name one value per component"))
    }

    /// The `/SMask` and `/Mask` streams an image names, each to be cleared on its own grid, or a
    /// refusal naming a mask the removal cannot clear.
    ///
    /// §12.5.6.23 forbids hiding what is removed — "clipping or image masks shall not be used to
    /// hide that data" — and a mask is also image data in its own right: §11.6.5.2's soft-mask
    /// image and §8.9.6.3's explicit mask each carry, sample by sample, the shape of the picture
    /// they belong to. So the portion under the region is destroyed in the mask as well as in the
    /// picture. Both are placed on the picture's unit square — "since all images shall be defined
    /// on the unit square in user space, their boundaries on the page will coincide" (§8.9.6.3)
    /// — so the picture's placement is the mask's, and the mask's own `/Width` and `/Height` are
    /// the grid its samples are cleared on.
    ///
    /// A §8.9.6.4 colour-key array is not image data: it is a test on the picture's samples,
    /// "colour values before decoding with the Decode array". Every picture is written as the
    /// integers its dictionary describes, so the ranges still test the samples they were written
    /// against and are carried with the dictionary (ADR 1371). A soft mask's §11.6.5.2 `/Matte`
    /// is read here and answered by [`Walk::matte_fill`].
    fn stated_masks(&self, shown: &str, stream: &Stream) -> Result<StatedMasks, String> {
        let mut masks = StatedMasks::default();
        for (key, role) in [("SMask", Role::SoftMask), ("Mask", Role::ExplicitMask)] {
            let Some(entry) = stream.dict.get(key) else {
                continue;
            };
            let target = self.document.resolve(entry);
            match (&target, entry.as_reference()) {
                (Object::Stream(mask), Some(id)) => {
                    if role == Role::SoftMask {
                        let matte = self.document.get_key(&mask.dict, "Matte");
                        if let Some(items) = matte.as_array() {
                            let values: Option<Vec<f32>> = items
                                .iter()
                                .map(|item| self.document.resolve(item).as_number().map(narrow))
                                .collect();
                            masks.matte = Some(values.ok_or_else(|| {
                                format!(
                                    "§11.6.5.2: the soft mask of the image /{shown} states a \
                                     /Matte that is not an array of numbers; the page is refused"
                                )
                            })?);
                        }
                    }
                    masks.stated.push(StatedMask { id, role });
                }
                (Object::Stream(_), None) => {
                    return Err(format!(
                        "§8.9.5: the image /{shown}'s /{key} is a direct stream this removal \
                         cannot replace; the page is refused"
                    ));
                }
                // Anything else names no mask image: nothing to clear.
                _ => {}
            }
        }
        Ok(masks)
    }

    /// Plans clearing one mask a picture names, on the mask's own grid and under the picture's
    /// placement, or refuses by name.
    ///
    /// The mask is copied rather than replaced wherever the picture is — a picture another page
    /// draws keeps its mask with it — and wherever the mask is reached from anything else as well
    /// (ADR 1196).
    fn plan_mask_clear(
        &self,
        picture: &str,
        mask: &StatedMask,
        picture_private: bool,
    ) -> Result<ImageClear, String> {
        let key = if mask.role == Role::SoftMask {
            "SMask"
        } else {
            "Mask"
        };
        let shown = format!("{picture}'s /{key}");
        let object = self.document.get(mask.id);
        let stream = object
            .as_stream()
            .ok_or_else(|| format!("the image /{shown} is not a stream; the page is refused"))?;
        let image = self.document.image_stream(stream).ok_or_else(|| {
            format!("the image /{shown} did not decode to samples; the page is refused")
        })?;
        let mut clear = if let Some(codec) = &image.codec {
            self.plan_codec_clear(&shown, mask.id, stream, (codec, &image.data), mask.role)?
        } else {
            self.plan_packed_clear(&shown, mask.id, stream, &image.data, mask.role)?
        };
        clear.private = picture_private || !self.owns(mask.id, "XObject");
        Ok(clear)
    }

    /// Plans clearing a codec-free image in its own packed grid (§8.9.5.2), or refuses by name.
    fn plan_packed_clear(
        &self,
        shown: &str,
        image_id: ObjectId,
        stream: &Stream,
        data: &[u8],
        role: Role,
    ) -> Result<ImageClear, String> {
        let layout = self.image_layout(&stream.dict, shown)?;
        let stride = row_stride(layout)
            .ok_or_else(|| format!("the image /{shown}'s grid overflows; the page is refused"))?;
        let expected = stride
            .checked_mul(layout.height)
            .ok_or_else(|| format!("the image /{shown}'s grid overflows; the page is refused"))?;
        if data.len() < expected {
            return Err(format!(
                "§8.9.5: the image /{shown}'s sample data is shorter than its {}×{} grid; the \
                 page is refused rather than clear samples that are not there",
                layout.width, layout.height
            ));
        }
        Ok(ImageClear {
            image_id,
            ctm: self.ctm,
            regions: Arc::clone(&self.regions),
            layout,
            private: !self.owns(image_id, "XObject"),
            role,
            source: Source::Packed,
            fill: None,
            split: Split::NONE,
            copy: None,
            of: None,
        })
    }

    /// Plans clearing an image behind a codec from the samples its filter delivers, or refuses
    /// by name (§8.9.5, §7.4.8, §7.4.6, §7.4.7, §7.4.9).
    ///
    /// A codec's stream bytes are its input, not samples, so the packed-grid destruction the
    /// codec-free path takes cannot address them. But a codec is a filter, and Table 87 says what
    /// it delivers: "a CCITTFaxDecode or JBIG2Decode filter shall always deliver 1-bit samples, a
    /// RunLengthDecode or DCTDecode filter shall always deliver 8-bit samples". Those samples are
    /// the image's own — the integers its `/ColorSpace`, `/Decode`, colour key and a mask's
    /// `/Matte` describe — so they are taken from the codec run as a filter
    /// ([`pdf_model::image::filter_samples`], under the process's isolation as the interpreter
    /// runs it: confined in the program, principle 3), cleared in the grid the dictionary states,
    /// and written under `FlateDecode` with the dictionary carried: a lossless, non-codec filter,
    /// so the cleared region is exactly the zero it was set to and cannot round-trip back through
    /// a codec that would leak it (ADR 1371).
    ///
    /// A `JPXDecode` image is written as its own integers ([`Walk::plan_jpx_clear`]), and one
    /// that is an image mask as the one-bit samples §7.4.9 requires of it
    /// ([`Walk::plan_jpx_stencil_clear`]).
    ///
    /// Refused, each for the clause it answers to (trap 5, principle 1): an image that does not
    /// decode; one whose filter stopped short of its grid or concealed damaged rows, whose missing
    /// rows are not the image's; one decoded off the grid the dictionary states; and one whose
    /// dictionary contradicts what the filter delivers ([`Walk::filtered_layout`]).
    #[expect(
        clippy::doc_markdown,
        reason = "the comment quotes Table 87 and §7.4.9 verbatim, and a quotation is not marked up"
    )]
    fn plan_codec_clear(
        &self,
        shown: &str,
        image_id: ObjectId,
        stream: &Stream,
        (codec, codestream): (&[u8], &[u8]),
        role: Role,
    ) -> Result<ImageClear, String> {
        let stencil = matches!(
            self.document.get_key(&stream.dict, "ImageMask"),
            Object::Boolean(true)
        );
        if codec == b"JPXDecode" {
            return if stencil {
                self.plan_jpx_stencil_clear(shown, image_id, stream, codestream, role)
            } else {
                self.plan_jpx_clear(shown, image_id, stream, codestream, role)
            };
        }
        let filtered =
            pdf_model::image::filter_samples(self.document, stream).map_err(|error| {
                if let ImageError::UnsupportedFilter { filter } = &error {
                    format!(
                        "§8.9.5: the image /{shown} is encoded with the {filter} codec, whose \
                     samples this removal does not re-encode; the page is refused"
                    )
                } else {
                    format!(
                        "§8.9.5: the codec image /{shown} did not decode to samples ({error}); the \
                     page is refused"
                    )
                }
            })?;
        if let Some(said) = &filtered.shortfall {
            return Err(format!(
                "§8.9.5: the codec image /{shown} decoded short of its grid ({said}); the page is \
                 refused rather than redact a partial decode"
            ));
        }
        self.plan_filtered_clear(
            shown,
            image_id,
            stream,
            (
                Arc::from(filtered.data),
                (filtered.width, filtered.height),
                filtered.components,
                filtered.bits,
            ),
            role,
        )
    }

    /// The clear of samples a filter delivered, once they are held to the grid and the shape the
    /// dictionary states ([`Walk::filtered_layout`]).
    fn plan_filtered_clear(
        &self,
        shown: &str,
        image_id: ObjectId,
        stream: &Stream,
        (data, grid, components, bits): (Arc<[u8]>, (u32, u32), usize, u8),
        role: Role,
    ) -> Result<ImageClear, String> {
        let layout = self.filtered_layout(shown, &stream.dict, (grid, components, bits))?;
        let expected = row_stride(layout)
            .and_then(|stride| stride.checked_mul(layout.height))
            .ok_or_else(|| format!("the image /{shown}'s grid overflows; the page is refused"))?;
        if data.len() < expected {
            return Err(format!(
                "§8.9.5: the codec image /{shown} delivered fewer samples than its {}×{} grid; \
                 the page is refused rather than clear samples that are not there",
                layout.width, layout.height
            ));
        }
        Ok(ImageClear {
            image_id,
            ctm: self.ctm,
            regions: Arc::clone(&self.regions),
            layout,
            private: !self.owns(image_id, "XObject"),
            role,
            source: Source::Filtered(data),
            fill: None,
            split: Split::NONE,
            copy: None,
            of: None,
        })
    }

    /// The layout of samples a filter delivered, held to what the dictionary states, or the
    /// refusal naming the contradiction.
    ///
    /// The raster has to be the image's own grid, which is what the dictionary states
    /// (§8.9.5.1 Table 87) and, for a `DCTDecode` frame, what §7.4.8 puts in the encoded data;
    /// where the two part, the samples written back would not be the image the dictionary
    /// describes. The components have to be the colour space's, which is what interprets them,
    /// and an image mask's samples one bit: Table 87 says "\[i]f ImageMask is true , the value of
    /// BitsPerComponent , if present, shall be 1". The depth is the filter's, which Table 87 makes
    /// the dictionary's to be "consistent with", so the written dictionary states it
    /// ([`super::Described::Filtered`]).
    #[expect(
        clippy::doc_markdown,
        reason = "the comment quotes Table 87 and §7.4.9 verbatim, and a quotation is not marked up"
    )]
    pub(super) fn filtered_layout(
        &self,
        shown: &str,
        dict: &Dictionary,
        (grid, components, bits): ((u32, u32), usize, u8),
    ) -> Result<ImageLayout, String> {
        let stated = (
            positive_dim(self.document, dict, "Width", shown)?,
            positive_dim(self.document, dict, "Height", shown)?,
        );
        let width = usize::try_from(grid.0).map_err(|_| {
            format!("the codec image /{shown}'s grid overflows; the page is refused")
        })?;
        let height = usize::try_from(grid.1).map_err(|_| {
            format!("the codec image /{shown}'s grid overflows; the page is refused")
        })?;
        if stated != (width, height) {
            return Err(format!(
                "§8.9.5: the codec image /{shown} states a {}×{} grid and decoded to {width}×\
                 {height}, so the samples this removal would write back are not the image's own; \
                 the page is refused",
                stated.0, stated.1
            ));
        }
        let stencil = matches!(
            self.document.get_key(dict, "ImageMask"),
            Object::Boolean(true)
        );
        if stencil {
            if (components, bits) != (1, 1) {
                return Err(format!(
                    "§8.9.5.1: the image mask /{shown}'s filter delivered {components} \
                     component(s) of {bits} bits, where Table 87 gives an image mask one bit a \
                     sample; the page is refused"
                ));
            }
        } else {
            let space = self.document.get_key(dict, "ColorSpace");
            let stated_components = ColourSpace::parse(self.document, &space, &self.resources)
                .map(|resolved| resolved.components())
                .filter(|count| *count > 0)
                .ok_or_else(|| {
                    format!(
                        "the image /{shown}'s colour space is one this removal cannot count the \
                         components of; the page is refused"
                    )
                })?;
            if stated_components != components {
                return Err(format!(
                    "§8.9.5.1: the image /{shown}'s colour space takes {stated_components} \
                     component(s) and its filter delivered {components}, so the samples are not \
                     the ones the dictionary describes; the page is refused"
                ));
            }
        }
        Ok(ImageLayout {
            width,
            height,
            components,
            bits: usize::from(bits),
        })
    }

    /// Plans clearing a `JPXDecode` image mask on the one-bit samples §7.4.9 requires of it, or
    /// refuses by name.
    ///
    /// §7.4.9: "If ImageMask is true , the JPEG 2000 data shall provide a single colour channel
    /// with 1-bit samples". Those are the samples §8.9.6.2's stencil is made of, so they are taken
    /// as the decoder's own integers at full resolution ([`pdf_model::image::jpx_samples`]),
    /// packed as §8.9.5.2 lays out one-bit samples, and cleared and carried as any filter's are
    /// ([`Walk::plan_filtered_clear`]).
    #[expect(
        clippy::doc_markdown,
        reason = "the comment quotes Table 87 and §7.4.9 verbatim, and a quotation is not marked up"
    )]
    fn plan_jpx_stencil_clear(
        &self,
        shown: &str,
        image_id: ObjectId,
        stream: &Stream,
        codestream: &[u8],
        role: Role,
    ) -> Result<ImageClear, String> {
        let samples = self.jpx_whole(shown, stream, codestream)?;
        if samples.components != 1 || samples.depths.as_slice() != [1] {
            return Err(format!(
                "§7.4.9: the JPEG 2000 image mask /{shown} decoded to {} channel(s) of {:?} bits, \
                 where the clause requires \"a single colour channel with 1-bit samples\"; the \
                 page is refused",
                samples.components, samples.depths
            ));
        }
        let width = usize::try_from(samples.width).unwrap_or(0);
        let stride = width.div_ceil(8);
        let mut packed =
            vec![0u8; stride.saturating_mul(usize::try_from(samples.height).unwrap_or(0))];
        if width > 0 {
            for (row, line) in samples.colour.chunks_exact(width).enumerate() {
                for (col, sample) in line.iter().enumerate() {
                    if *sample != 0
                        && let Some(cell) =
                            packed.get_mut(row.saturating_mul(stride).saturating_add(col / 8))
                    {
                        *cell |= 0x80u8 >> (col % 8);
                    }
                }
            }
        }
        self.plan_filtered_clear(
            shown,
            image_id,
            stream,
            (Arc::from(packed), (samples.width, samples.height), 1, 1),
            role,
        )
    }

    /// A `JPXDecode` image's own samples at full resolution, within the operator's budget, or
    /// the refusal naming why not — one sentence for each reason (ADRs 1333, 2293).
    ///
    /// The budget's sentence is said where the codestream's grid is past the budget
    /// ([`Self::past_the_sample_budget`]): such a codestream would come back at a reduced
    /// resolution level, which would resample every sample outside the region, so it is refused
    /// with the flag that raises the budget. Any other refusal from the decoder is given in the
    /// decoder's words, since no budget decided it (ADR 7070). A colour space no PDF space restates — PIMA 7667's
    /// e-sRGB and e-sYCC, or a stated `/ColorSpace` this crate does not read — is no question of
    /// resolution and is refused in its own words, as is anything else the decode reported.
    fn jpx_whole(
        &self,
        shown: &str,
        stream: &Stream,
        codestream: &[u8],
    ) -> Result<pdf_model::image::JpxSamples, String> {
        pdf_model::image::jpx_samples(
            self.document,
            &stream.dict,
            &self.resources,
            (codestream, self.image_samples),
        )
        .map_err(|error| match error {
            ImageError::Sandboxed { detail } if self.past_the_sample_budget(codestream) => format!(
                "§7.4.9: the JPEG 2000 image /{shown} was not decoded to its own samples at \
                 full resolution ({detail}); a reduced resolution level would resample every \
                 sample outside the region, so the page is refused — an operator whose machine \
                 can hold a larger decode states it with --image-samples"
            ),
            ImageError::Sandboxed { detail } => format!(
                "§7.4.9: the JPEG 2000 image /{shown} was not decoded to its own samples: the \
                 decoder said {detail}; the page is refused"
            ),
            ImageError::UnsupportedColourSpace { space } => format!(
                "§7.4.9: the JPEG 2000 image /{shown} is in a colour space this removal cannot \
                 write its samples back under — {space} — so the page is refused"
            ),
            other => format!(
                "§7.4.9: the JPEG 2000 image /{shown} was not decoded to its own samples \
                 ({other}); the page is refused"
            ),
        })
    }

    /// Whether `codestream`'s image area in all its components is more samples than the
    /// operator's budget, which is when a refusal from the decoder is the budget's (ADR 7070).
    ///
    /// The decoder counts, before it decodes anything, the channels its colour space states and
    /// an opacity channel, which together are `SIZ`'s `Csiz` wherever no palette re-addresses the
    /// components (ISO/IEC 15444-1 I.5.3.4, I.5.3.5): over the budget here is then the budget's
    /// refusal, and within it the decoder's own, whose words alone are the reason. Where a
    /// palette makes the two counts differ, the decoder's words are quoted in either sentence
    /// and name the budget themselves where it is the cause. A header this cannot read is not
    /// the budget's.
    fn past_the_sample_budget(&self, codestream: &[u8]) -> bool {
        let Some(siz) = pdf_model::jpeg2000::Headers::parse(codestream)
            .ok()
            .and_then(|headers| headers.codestream)
        else {
            return false;
        };
        let width = u64::from(siz.grid_width.saturating_sub(siz.x_offset));
        let height = u64::from(siz.grid_height.saturating_sub(siz.y_offset));
        let components = u64::try_from(siz.depths.len()).unwrap_or(u64::MAX);
        width.saturating_mul(height).saturating_mul(components) > self.image_samples
    }

    /// Plans clearing a `JPXDecode` image on its own samples, or refuses by name (ADRs 1333,
    /// 1371).
    ///
    /// §12.5.6.23 destroys "that portion of the image data" and says nothing of the rest, which
    /// is therefore to be carried as the file had it. The decoder delivers the codestream's
    /// components as integers at a precision Table 87 leaves to the processor —
    /// "\[t]he bit depth is determined by the PDF processor in the process of decoding the JPEG
    /// 2000 image" — each component at its own depth where §7.4.9's "\[t]he colour components in
    /// an image may have different numbers of bits per sample" applies, and in the colour space
    /// §7.4.9's precedence names. Table 87 has one depth for an image — "the number of bits shall
    /// be the same for all colour components" — so the integers are written back under
    /// `FlateDecode` unchanged in the field of the widest ([`pdf_model::image::jpx_samples`]):
    /// eight bits where every component is eight or fewer, sixteen above, with each component's
    /// own `/Decode` pair widened from its own depth so §8.9.5.2's map gives every integer the
    /// value it had ([`widened_decode`]). Nothing outside the region is converted, requantised or
    /// resampled, so a colour key's ranges and a soft mask's `/Matte` still describe the samples
    /// they were written against and are carried with them. Table 87's `/SMaskInData` opacity
    /// becomes the soft-mask image the table has the processor "create", at the same depth.
    fn plan_jpx_clear(
        &self,
        shown: &str,
        image_id: ObjectId,
        stream: &Stream,
        codestream: &[u8],
        role: Role,
    ) -> Result<ImageClear, String> {
        self.jpx_admits_a_clear(shown, stream, codestream)?;
        let samples = self.jpx_whole(shown, stream, codestream)?;
        let stated = (
            positive_dim(self.document, &stream.dict, "Width", shown)?,
            positive_dim(self.document, &stream.dict, "Height", shown)?,
        );
        let width = usize::try_from(samples.width).unwrap_or(0);
        let height = usize::try_from(samples.height).unwrap_or(0);
        if stated != (width, height) {
            // §7.4.9 NOTE 3: a codestream over the decoder's sample budget "can select and
            // decode only the data making up a lower-resolution version", and a raster on that
            // grid is not the image — written back, it would resample everything outside the
            // region as well.
            return Err(format!(
                "§7.4.9: the JPEG 2000 image /{shown} states a {}×{} grid and the decoder's \
                 budget delivered a reduced resolution level of {width}×{height}, so the \
                 samples this removal would write back are not the image's own; the page is \
                 refused",
                stated.0, stated.1
            ));
        }
        if role == Role::SoftMask && samples.components != 1 {
            return Err(format!(
                "§11.6.5.2: the soft-mask image /{shown} decoded to {} colour components where \
                 Table 143 requires DeviceGray; the page is refused",
                samples.components
            ));
        }
        if samples.premultiplied && samples.space == pdf_model::image::JpxSpace::Stated {
            let entry = self.document.get_key(&stream.dict, "ColorSpace");
            if matches!(
                ColourSpace::parse(self.document, &entry, &self.resources),
                Some(ColourSpace::Indexed { .. })
            ) {
                return Err(format!(
                    "§8.9.5.1: the JPEG 2000 image /{shown} states /SMaskInData 2 over an \
                     Indexed space, whose indices no opacity can have multiplied; the page is \
                     refused"
                ));
            }
        }
        // The field the sandbox carried each sample in: one to five bytes (ADR 2470).
        let bits = pdf_sandbox::Raster::field_bytes(samples.precision).saturating_mul(8);
        let (signed, container) = Self::jpx_statements(shown, codestream, &samples)?;
        let decode = samples
            .decode
            .iter()
            .zip(&samples.depths)
            .flat_map(|(pair, depth)| widened_decode(&[*pair], *depth, bits))
            .collect();
        let opacity_decode = widened_decode(&[(0.0, 1.0)], samples.opacity_depth, bits);
        let layout = ImageLayout {
            width,
            height,
            components: samples.components,
            bits,
        };
        self.no_unwritable_zero_kept(shown, &samples, layout)?;
        let own = OwnRaster {
            space: samples.space.clone(),
            bits,
            decode,
            opacity_decode,
            premultiplied: samples.premultiplied,
            depths: samples.depths.clone(),
            opacity_depth: samples.opacity_depth,
            pairs: samples.decode.clone(),
            signed,
            container,
        };
        Ok(ImageClear {
            image_id,
            ctm: self.ctm,
            regions: Arc::clone(&self.regions),
            layout,
            private: !self.owns(image_id, "XObject"),
            role,
            source: Source::Own(Decoded {
                samples: Arc::from(samples.colour.as_slice()),
                opacity: samples.opacity.map(|alpha| Arc::from(alpha.as_slice())),
                own: Arc::new(own),
            }),
            fill: None,
            split: Split::NONE,
            copy: None,
            of: None,
        })
    }

    /// Refuses the page where a sample this placement leaves in place is one a 38-bit codestream
    /// cannot state: the integer 0 of a 38-bit component, or of a 38-bit opacity channel, outside
    /// the region (ADR 6165, the owner's `doc/questions/A2246`).
    ///
    /// ISO/IEC 15444-1 E-2 gives a coefficient at most 37 magnitude bits, and a 38-bit 0's
    /// coefficient after G.1.2's shift is −2^37. A cleared sample is set to 1 instead
    /// ([`super::deep::cleared_floor`]), but a 0 the region does not reach is one of the samples
    /// §12.5.6.23 has carried as the file stated them, and no 38-bit codestream can, so the page is
    /// refused by name rather than any sample moved. The region is this placement's; a sample only
    /// another placement's region reaches is refused here too, which is loud and not a loss.
    fn no_unwritable_zero_kept(
        &self,
        shown: &str,
        samples: &pdf_model::image::JpxSamples,
        layout: ImageLayout,
    ) -> Result<(), String> {
        let opacity = samples.opacity.as_deref().map(|alpha| {
            (
                alpha,
                ImageLayout {
                    components: 1,
                    ..layout
                },
                std::slice::from_ref(&samples.opacity_depth),
                true,
            )
        });
        let colour = (
            samples.colour.as_slice(),
            layout,
            samples.depths.as_slice(),
            false,
        );
        for (data, plane_layout, depths, is_opacity) in std::iter::once(colour).chain(opacity) {
            let Some(floor) = deep::cleared_floor(depths) else {
                continue;
            };
            let stride = row_stride(plane_layout)
                .ok_or_else(|| format!("the image /{shown}'s grid overflows"))?;
            let mut kept = data.to_vec();
            super::clear_region(
                &mut kept,
                stride,
                plane_layout,
                (self.ctm, &self.regions),
                Some(&floor),
            );
            let zero = first_unwritable_zero(
                &kept,
                plane_layout.bits / 8,
                plane_layout.components,
                &floor,
            );
            if let Some(index) = zero {
                let components = at_least_one(plane_layout.components);
                let width = at_least_one(layout.width);
                let pixel = index / components;
                let channel = if is_opacity {
                    "opacity channel".to_owned()
                } else {
                    format!("component {}", index % components)
                };
                return Err(format!(
                    "§7.4.9 and ISO/IEC 15444-1 E-2: the JPEG 2000 image /{shown}'s 38-bit {channel} \
                     holds the integer 0 outside the region, at row {} column {}; a 38-bit \
                     codestream states no 0 (its coefficient -2^37 needs 38 magnitude bits, and \
                     E-2 gives at most 37), so the samples outside the region cannot be written \
                     back as the file states them; the page is refused",
                    pixel / width,
                    pixel % width
                ));
            }
        }
        Ok(())
    }

    /// What the source file stated that its samples do not carry, and that a writer of a deep or
    /// signed image restates (ADRs 2480, 2481): which components `Ssiz` states signed, the colour
    /// components first and the opacity channel last, and the first colour specification box.
    ///
    /// ISO/IEC 15444-1 Table A-11 gives a signed component a sign bit in its `Ssiz`, and ISO
    /// 32000-2 §8.9.5.2 defines no map from a signed value, so the decoder's integers are written
    /// back as they came and the sign statement alone is kept. A signed component of an image
    /// whose codestream has other components than the raster's (a palette's indices, an opacity
    /// the dictionary does not ask for) cannot be matched to a plane: past sixteen bits, where
    /// the image can go back only as JPEG 2000, the page is refused by name, and otherwise it is
    /// cleared under `FlateDecode` without the statement. The colour box is read, and refused
    /// where it cannot be written, only for an image that goes back as JPEG 2000.
    fn jpx_statements(
        shown: &str,
        codestream: &[u8],
        samples: &pdf_model::image::JpxSamples,
    ) -> Result<(Vec<bool>, deep::Container), String> {
        let headers = pdf_model::jpeg2000::Headers::parse(codestream).map_err(|error| {
            format!(
                "§7.4.9: the JPEG 2000 image /{shown} does not state its own precision \
                 ({error}); the page is refused rather than re-encode a grid this removal \
                 cannot show it preserves"
            )
        })?;
        let states = headers
            .codestream
            .as_ref()
            .map_or_else(|| headers.component_depths(), |first| first.depths.clone());
        let planes = samples
            .components
            .saturating_add(usize::from(samples.opacity.is_some()));
        let mut signed: Vec<bool> = states.iter().map(|depth| depth.signed).collect();
        if !signed.iter().any(|flag| *flag) {
            signed.clear();
        } else if signed.len() != planes {
            if samples.precision > 16 {
                return Err(format!(
                    "ISO/IEC 15444-1 Table A-11: the JPEG 2000 image /{shown} states {} \
                     components, some of them signed, and the decoder delivered {planes}; this \
                     removal cannot say which delivered plane each sign belongs to, so the page \
                     is refused",
                    signed.len()
                ));
            }
            // An image of sixteen bits or fewer goes back under `FlateDecode` as the samples
            // it holds, which state no sign: the page is cleared without the statement it
            // could not place (ADR 2481).
            signed.clear();
        }
        if samples.precision <= 16 && signed.is_empty() {
            return Ok((signed, deep::Container::File(None)));
        }
        let container = match Self::jpx_container(shown, codestream, &headers, samples.components) {
            Ok(found) => found,
            // A signed image of sixteen bits or fewer whose colour box cannot be written is
            // cleared under `FlateDecode` without the sign statement (ADR 2481).
            Err(_) if samples.precision <= 16 => {
                return Ok((Vec::new(), deep::Container::File(None)));
            }
            Err(refusal) => return Err(refusal),
        };
        Ok((signed, container))
    }

    /// What the cleared samples go back in: a file under the first colour specification box
    /// the source stated, as a writer of a JPX file restates it (ADR 2480); a raw codestream
    /// where the source was a raw codestream of a colour count no enumeration describes (ADR
    /// 7053); or a refusal where neither can be written.
    fn jpx_container(
        shown: &str,
        codestream: &[u8],
        headers: &pdf_model::jpeg2000::Headers<'_>,
        components: usize,
    ) -> Result<deep::Container, String> {
        let colour_box = match headers.colour.first() {
            Some(first) => Some(deep::StatedColour::from_header(first).map_err(|detail| {
                format!(
                    "§7.4.9: the JPEG 2000 image /{shown} states {detail}, which this removal \
                     cannot write back as JPEG 2000; the page is refused"
                )
            })?),
            None => None,
        };
        if colour_box.is_some() || matches!(components, 1 | 3 | 4) {
            return Ok(deep::Container::File(colour_box));
        }
        // §7.4.9 has the filter "expect to read a full JPX file structure", and no colour
        // specification its baseline admits describes this many channels: the source departed
        // by being a raw codestream, and writing it back as one carries that departure and
        // makes none (`doc/questions/A2308`).
        if pdf_jpx_write::is_bare_codestream(codestream) {
            return Ok(deep::Container::Codestream);
        }
        Err(format!(
            "§7.4.9: the JPEG 2000 image /{shown} is a JP2 or JPX file of {components} colour \
             components that states no colour specification box, which ISO/IEC 15444-1 I.5.3 \
             makes required; this removal writes back the box the file stated and invents none \
             (ITU-T T.801 M.11.7.2), so the page is refused"
        ))
    }

    /// The conditions a `JPXDecode` image's codestream has to meet before its samples are
    /// cleared.
    ///
    /// §12.5.6.23 asks for one thing of an image — "that portion of the image data shall be
    /// destroyed; clipping or image masks shall not be used to hide that data" — and says nothing
    /// about the encoding the rest of it survives in. So decoding the codestream, zeroing the
    /// region's samples and writing the whole grid back under `FlateDecode` *is* the destruction
    /// the clause asks for: the removed samples are in the output in no form at all, and the ones
    /// outside the region are the values a reader decoded before, carried losslessly. That the
    /// codestream was lossy does not weaken it — the samples a reader sees are the decoder's
    /// output, and those are exactly what is re-encoded. What has to hold before that
    /// (ADRs 1248, 1333, 1371):
    ///
    /// - **Table 87's `/SMaskInData` is one of the three codes it defines.** Codes 1 and 2 say
    ///   the codestream carries an opacity channel from which "\[a] PDF processor shall create a
    ///   soft-mask image", and [`Walk::plan_jpx_clear`] writes that image (ADR 1277).
    /// - **Every component's integers are read exactly.** §7.4.9 lets a component be "between 1
    ///   to 38 inclusive" bits, and Table 87 lets every other filter's samples be at most sixteen
    ///   — "\[t]he value shall be 1 , 2 , 4 , 8 , or (from PDF 1.5) 16" — so a deeper component
    ///   goes back as JPEG 2000 (ADR 2470). What bounds it is the decoder: it carries a sample in
    ///   an `f32`, exact to [`pdf_sandbox::MAX_PRECISION`] bits, and a deeper component's
    ///   integers outside the region would be carried coarser than the file states them.
    fn jpx_admits_a_clear(
        &self,
        shown: &str,
        stream: &Stream,
        codestream: &[u8],
    ) -> Result<(), String> {
        match self.document.integer_key(&stream.dict, "SMaskInData") {
            None | Some(0..=2) => {}
            Some(other) => {
                return Err(format!(
                    "§8.9.5.1: the JPEG 2000 image /{shown} states /SMaskInData {other}, a code \
                     Table 87 does not define; the page is refused rather than guess what its \
                     samples carry"
                ));
            }
        }
        let headers = pdf_model::jpeg2000::Headers::parse(codestream).map_err(|error| {
            format!(
                "§7.4.9: the JPEG 2000 image /{shown} does not state its own precision \
                 ({error}); the page is refused rather than re-encode a grid this removal \
                 cannot show it preserves"
            )
        })?;
        let depths = headers.component_depths();
        if depths.is_empty() {
            return Err(format!(
                "§7.4.9: the JPEG 2000 image /{shown} states no component precision at all, so \
                 this removal cannot show its re-encode preserves the samples outside the \
                 region; the page is refused"
            ));
        }
        if let Some(deep) = depths
            .iter()
            .map(|depth| depth.bits)
            .find(|bits| *bits > pdf_sandbox::MAX_PRECISION)
        {
            return Err(format!(
                "§7.4.9: the JPEG 2000 image /{shown} states a component of {deep} bits; Table 87 \
                 gives every other filter's sample at most sixteen, so its integers go back only \
                 as JPEG 2000, and this tree's decoder reads a component exactly to {} bits, so \
                 the integers outside the region cannot be carried as the file states them; the \
                 page is refused",
                pdf_sandbox::MAX_PRECISION
            ));
        }
        Ok(())
    }

    /// The image's sample layout (§8.9.5): its grid, colour components and bit depth.
    pub(super) fn image_layout(
        &self,
        dict: &Dictionary,
        shown: &str,
    ) -> Result<ImageLayout, String> {
        let width = positive_dim(self.document, dict, "Width", shown)?;
        let height = positive_dim(self.document, dict, "Height", shown)?;
        let is_mask = matches!(
            self.document.get_key(dict, "ImageMask"),
            Object::Boolean(true)
        );
        let (components, bits) = if is_mask {
            // §8.9.6.2: an image mask is one bit per sample and carries no colour space of its
            // own; §8.9.5.1 Table 87 requires /BitsPerComponent 1 where it is stated at all.
            (1, 1)
        } else {
            let space = self.document.get_key(dict, "ColorSpace");
            let components = ColourSpace::parse(self.document, &space, &self.resources)
                .map(|resolved| resolved.components())
                .filter(|components| *components > 0)
                .ok_or_else(|| {
                    format!(
                        "the image /{shown}'s colour space is one this removal cannot count the \
                         components of; the page is refused"
                    )
                })?;
            let bits = match self.document.integer_key(dict, "BitsPerComponent") {
                Some(bits @ (1 | 2 | 4 | 8 | 16)) => usize::try_from(bits).unwrap_or(8),
                _ => {
                    return Err(format!(
                        "§8.9.5: the image /{shown}'s /BitsPerComponent is not 1, 2, 4, 8 or 16; \
                         the page is refused"
                    ));
                }
            };
            (components, bits)
        };
        Ok(ImageLayout {
            width,
            height,
            components,
            bits,
        })
    }

    /// Whether the redacted page owns an object its stream names in the resource table `category`
    /// outright, so the removal may replace it rather than copy it: the whole document refers to
    /// it once, no form between the page and it is shared, and neither is the resource dictionary
    /// the stream resolves its names in nor the table that names it. An object this cannot prove
    /// is the page's is copied for the page instead (ADR 1196): any one of those dictionaries
    /// reached from another page or another form makes the object that one's too, however few
    /// references name the object itself.
    pub(super) fn owns(&self, id: ObjectId, category: &str) -> bool {
        self.inside_shared == 0
            && self.counts.get(&id.number) == Some(&1)
            && self.resources_held.private
            && self
                .resources
                .get(category)
                .is_none_or(|table| held_once(table, self.counts))
    }
}

/// The index, in the interleaved grid `kept` of `field`-byte samples, of the first one a 38-bit
/// codestream cannot state: a sample of a component whose `floor` is 1 — a 38-bit component,
/// [`deep::cleared_floor`] — that holds the integer 0. `None` where no such sample is 0.
///
/// ISO/IEC 15444-1 E-2 gives a coefficient at most 37 magnitude bits, and a 38-bit 0's coefficient
/// after G.1.2's shift is −2^37 (ADR 6165), so this is the one sample value the writer refuses;
/// every other component's 0, and every nonzero 38-bit sample, is one it writes.
fn first_unwritable_zero(
    kept: &[u8],
    field: usize,
    components: usize,
    floor: &[u32],
) -> Option<usize> {
    let components = at_least_one(components);
    kept.chunks_exact(field.max(1))
        .enumerate()
        .find(|(index, value)| {
            floor.get(*index % components) == Some(&1) && value.iter().all(|byte| *byte == 0)
        })
        .map(|(index, _)| index)
}

/// `n`, or 1 where `n` is 0: a divisor the division and remainder above cannot find zero.
fn at_least_one(n: usize) -> std::num::NonZeroUsize {
    std::num::NonZeroUsize::MIN.saturating_add(n.saturating_sub(1))
}

#[cfg(test)]
mod unwritable_zero_tests {
    //! The refusal of a 38-bit 0 the region leaves in place, read through its search: no writer
    //! in this tree encodes a 38-bit 0 (the codestream has no code for it), so no file reaches
    //! the refusal end to end, and the search is held here on grids written out by hand.

    use super::{deep, first_unwritable_zero};

    /// Five bytes a sample, the field `pdf_sandbox::Raster::field_bytes` gives past 32 bits.
    const FIELD: usize = 5;

    /// One five-byte field holding `value`'s low forty bits; the search reads only whether every
    /// byte is 0, so the order of the five is not what it tests.
    fn sample(value: u64) -> [u8; FIELD] {
        let bytes = value.to_be_bytes();
        [bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]]
    }

    /// A grid of pixels, each a 38-bit component and an 8-bit one widened to the same field.
    fn grid(pixels: &[(u64, u64)]) -> Vec<u8> {
        pixels
            .iter()
            .flat_map(|(deep, shallow)| sample(*deep).into_iter().chain(sample(*shallow)))
            .collect()
    }

    #[test]
    fn only_a_38_bit_component_is_cleared_to_one() {
        assert_eq!(deep::cleared_floor(&[38, 8]), Some(vec![1, 0]));
        assert_eq!(deep::cleared_floor(&[8, 38, 38]), Some(vec![0, 1, 1]));
        // Without a 38-bit component every zero is writable, and nothing is searched.
        assert_eq!(deep::cleared_floor(&[32, 16, 8]), None);
    }

    #[test]
    fn a_38_bit_zero_outside_the_region_is_found_where_it_stands() {
        let floor = deep::cleared_floor(&[38, 8]).expect("a 38-bit component is present");
        // Pixel 0 was cleared (its 38-bit sample set to 1, its 8-bit one to 0); pixel 1 is
        // outside the region and states a 38-bit 0: interleaved index 2, component 0.
        let kept = grid(&[(1, 0), (0, 200)]);
        assert_eq!(first_unwritable_zero(&kept, FIELD, 2, &floor), Some(2));
    }

    #[test]
    fn a_shallow_zero_and_a_nonzero_deep_sample_are_written() {
        let floor = deep::cleared_floor(&[38, 8]).expect("a 38-bit component is present");
        // Every 8-bit sample is 0 and every 38-bit one is not, the largest 38-bit value among them.
        let kept = grid(&[(1, 0), ((1 << 38) - 1, 0), (1 << 37, 0)]);
        assert_eq!(first_unwritable_zero(&kept, FIELD, 2, &floor), None);
    }

    #[test]
    fn a_38_bit_opacity_plane_is_searched_as_one_component() {
        let floor = deep::cleared_floor(&[38]).expect("the opacity channel is 38-bit");
        let kept: Vec<u8> = [7, 1, 0].into_iter().flat_map(sample).collect();
        assert_eq!(first_unwritable_zero(&kept, FIELD, 1, &floor), Some(2));
    }
}
