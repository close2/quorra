//! Unit tests for the image module's internals that name items of two of its modules or more; a
//! test of one module sits in that module (ADR 1912 §2). Each names the clause or the ADR whose
//! claim it checks.

use super::convert::convert_three;
use crate::colour::ColourSpace;

/// A calibrated space whose conversion is neither the identity nor a device one.
///
/// `CalRGB` with the sRGB primaries and a gamma of 2.2, which puts every sample through
/// [`crate::colour::cie_to_srgb`] and so through the transcendental functions the memo
/// exists to avoid — the same shape as the `ICCBased` photograph this split was measured on,
/// without needing a profile in a test.
fn calibrated() -> ColourSpace {
    ColourSpace::CalRgb {
        white: [0.9505, 1.0, 1.089],
        black: [0.0; 3],
        gamma: [2.2; 3],
        matrix: [
            0.4124, 0.2126, 0.0193, 0.3576, 0.7152, 0.1192, 0.1805, 0.0722, 0.9505,
        ],
    }
}

/// A photograph-shaped raster: bands of repeated colour, with a run that crosses every cut.
fn raster(pixels: usize) -> Vec<u8> {
    (0..pixels)
        .flat_map(|index| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a sample value, deliberately wrapped to repeat"
            )]
            let value = (index % 37) as u8;
            [value, value.wrapping_mul(3), value.wrapping_add(200), 255]
        })
        .collect()
}

/// **The picture does not depend on how the raster was divided.**
///
/// The property the parallel split rests on, checked the way `render-cpu`'s
/// `strip_parallelism` checks its own: run the same conversion at several band sizes and
/// demand the bytes are identical. It holds here for a reason that does *not* hold there —
/// [`SampleMemo`] memoises a pure function of a sample tuple, so a band boundary changes
/// which conversions are *repeated* and never which answer is given, while a curve clipped
/// by a strip's edge is genuinely a different curve (ADR 0138).
///
/// Band sizes 1 and 3 are the interesting ones: they make the memo miss almost every time,
/// which is exactly the case a wrong key would show up in.
///
/// [`SampleMemo`]: super::convert::SampleMemo
#[test]
fn a_band_boundary_changes_no_pixel() {
    let space = calibrated();
    let pixels = 5_000;
    let decode = super::space::Decode::from_pairs(
        &[],
        &super::space::ColourSpace::Resolved(space.clone()),
        8,
    );
    let mut serial = raster(pixels);
    convert_three(
        &space,
        &decode,
        &mut serial,
        None,
        &crate::colour::Conversion::device(),
    );
    // A conversion that changed nothing would pass every comparison below.
    assert_ne!(serial, raster(pixels), "the space converts nothing");

    for band in [1, 3, 64, 999, pixels, pixels * 2] {
        let mut split = raster(pixels);
        convert_three(
            &space,
            &decode,
            &mut split,
            Some(band),
            &crate::colour::Conversion::device(),
        );
        assert_eq!(split, serial, "band of {band} pixels");
    }
}

/// **A pixel's converted bytes are its own samples' conversion, whatever came before it.**
///
/// [`convert_three`] and [`convert_four`] answer a pixel equal to the one before it from that
/// one, and every other from the memo or the conversion (ADR 1469); this asks the conversion
/// itself for every pixel of a raster of runs, single pixels and alphas that differ inside a
/// run, and demands the same bytes — the alpha byte kept by the first, written opaque by the
/// second, which is what each did before. The second half's runs of 23 pixels cover whole blocks
/// of [`convert_three`]'s run test and end inside others, and the raster's last three pixels are
/// a tail no block reaches (ADR 2364).
#[test]
fn a_converted_pixel_is_its_own_samples_conversion() {
    let into = crate::colour::Conversion::device();
    let pixels: Vec<[u8; 4]> = (0..8_003usize)
        .map(|index| {
            // Runs of 1 to 9 equal samples, then of 23, under alphas that change inside them.
            let run = if index < 4_000 {
                index / (1 + index % 9)
            } else {
                4_000 + (index - 4_000) / 23
            };
            let value = u8::try_from(run % 251).expect("under 256");
            let alpha = u8::try_from(index % 256).expect("under 256");
            [value, value.wrapping_mul(7), value.wrapping_add(90), alpha]
        })
        .collect();
    let three = calibrated();
    let decode = super::space::Decode::from_pairs(
        &[],
        &super::space::ColourSpace::Resolved(three.clone()),
        8,
    );
    let mut converted: Vec<u8> = pixels.iter().flatten().copied().collect();
    convert_three(&three, &decode, &mut converted, None, &into);
    let four = ColourSpace::Cmyk;
    let decode_four = super::space::Decode::from_pairs(
        &[],
        &super::space::ColourSpace::Resolved(four.clone()),
        8,
    );
    let mut converted_four: Vec<u8> = pixels.iter().flatten().copied().collect();
    super::convert::convert_four(&four, &decode_four, &mut converted_four, None, &into);
    for (index, pixel) in pixels.iter().enumerate() {
        let value = |decode: &super::space::Decode, component: usize| {
            decode.value(component, usize::from(pixel[component]))
        };
        let colour = into.paint(
            &three,
            &[value(&decode, 0), value(&decode, 1), value(&decode, 2)],
        );
        let wanted = [
            super::convert::channel(colour.r),
            super::convert::channel(colour.g),
            super::convert::channel(colour.b),
            pixel[3],
        ];
        assert_eq!(converted[index * 4..index * 4 + 4], wanted, "pixel {index}");
        let colour = into.paint(
            &four,
            &[
                value(&decode_four, 0),
                value(&decode_four, 1),
                value(&decode_four, 2),
                value(&decode_four, 3),
            ],
        );
        let wanted = [
            super::convert::channel(colour.r),
            super::convert::channel(colour.g),
            super::convert::channel(colour.b),
            255,
        ];
        assert_eq!(
            converted_four[index * 4..index * 4 + 4],
            wanted,
            "pixel {index}"
        );
    }
}

/// **A soft mask multiplied in place is the combination [`apply_soft_mask`] would have built.**
///
/// On a pair on one grid, at a size the pool divides and one it does not, every byte of
/// [`opacity_multiplied_in_place`]'s raster is [`combine_on_the_finer_grid`]'s
/// under the same closure; and a raster something else still holds, or a mask on another
/// grid, is left untouched for that function to combine (ADR 1469).
///
/// [`opacity_multiplied_in_place`]: super::combine::opacity_multiplied_in_place
/// [`combine_on_the_finer_grid`]: super::combine::combine_on_the_finer_grid
#[test]
fn a_mask_multiplied_in_place_is_the_combination() {
    let raster = |width: u32, height: u32, seed: usize| pdf_render::Image {
        width,
        height,
        data: (0..(width * height * 4) as usize)
            .map(|index| u8::try_from((index * 53 + seed) % 256).expect("under 256"))
            .collect::<Vec<u8>>()
            .into(),
        interpolate: false,
        sample_alpha: pdf_render::SampleAlpha::Opacity,
        layout: pdf_render::SampleLayout::Rgba,
    };
    let plane = |raster: pdf_render::Image| {
        super::soft_mask::MaskPlane::of_decoded(super::Flattened {
            image: raster,
            shortfall: None,
        })
    };
    for (width, height) in [(7, 5), (640, 512)] {
        let (image, mask) = (raster(width, height, 1), raster(width, height, 7));
        let wanted = super::combine::combine_on_the_finer_grid(
            &image,
            super::combine::MaskSamples::of_raster(&mask),
            |colour, sample| (colour, sample[0]),
        );
        let mask = plane(mask);
        // The mask held as a plane combines to the bytes it did as the raster it came from.
        let combined =
            super::combine::combine_on_the_finer_grid(&image, mask.samples(), |colour, sample| {
                (colour, sample[0])
            });
        assert_eq!(combined.data, wanted.data, "{width}x{height} as a plane");
        let mut multiplied = image.clone();
        // The clone shares the samples, so nothing may be written through it.
        assert!(!super::combine::opacity_multiplied_in_place(
            &mut multiplied,
            mask.samples()
        ));
        assert_eq!(multiplied.data, image.data);
        drop(image);
        assert!(super::combine::opacity_multiplied_in_place(
            &mut multiplied,
            mask.samples()
        ));
        assert_eq!(multiplied.data, wanted.data, "{width}x{height}");
    }
    let mut image = raster(6, 4, 1);
    assert!(!super::combine::opacity_multiplied_in_place(
        &mut image,
        plane(raster(3, 4, 7)).samples()
    ));
}

/// An eight-bit grey or RGB image unpacked by the table route is the image the per-sample
/// route builds, pixel for pixel: a `/Decode` that is not the identity and the default one,
/// whose tables the route leaves unread (ADR 2348), a width whose rows are not a multiple of
/// eight bytes, and a stream that stops two and a half samples into its last row, whose
/// uncarried samples §7.3.8.2 leaves unpainted (ADR 1433).
#[test]
fn the_table_route_unpacks_the_per_sample_routes_pixels() {
    for (space, stated) in [
        (super::space::ColourSpace::Gray, vec![1.0_f32, 0.0]),
        (
            super::space::ColourSpace::Rgb,
            vec![0.2, 0.9, 1.0, 0.0, 0.0, 0.5],
        ),
        (super::space::ColourSpace::Gray, vec![]),
        (super::space::ColourSpace::Rgb, vec![]),
    ] {
        let decode = super::space::Decode::from_pairs(&stated, &space, 8);
        assert_eq!(decode.is_identity(), stated.is_empty(), "{space:?}");
        let into = super::Conversion::device();
        let samples = super::unpack::Samples {
            bits: 8,
            space: &space,
            decode: &decode,
            colour_key: None,
            fill: pdf_render::Color::BLACK,
            into: &into,
            matte: None,
        };
        let (width, height) = (13_usize, 7_usize);
        let components = space.components();
        let row_bytes = width * components;
        let short = row_bytes * (height - 1) + components * 2 + 1;
        let data: Vec<u8> = (0..short)
            .map(|index| u8::try_from((index * 37 + 11) % 256).expect("under 256"))
            .collect();
        assert!(super::unpack::eight_bit_device_tables(&samples).is_some());
        let tabled = super::unpack::unpack(
            &data,
            u32::try_from(width).expect("small"),
            u32::try_from(height).expect("small"),
            &samples,
        )
        .expect("unpacked");
        let mut expected = Vec::new();
        for y in 0..height {
            let start = (y * row_bytes).min(data.len());
            let row = &data[start..(start + row_bytes).min(data.len())];
            let carried = row.len() / components;
            for x in 0..width {
                if x < carried {
                    expected.extend_from_slice(&super::unpack::sample_rgba(
                        &samples,
                        None,
                        &mut None,
                        row,
                        x,
                        y * width + x,
                    ));
                } else {
                    expected.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        assert_eq!(*tabled, *expected, "{space:?}");
    }
}

/// The per-sample route's pixels for a one-component image, built from
/// [`sample_rgba`] row by row with §7.3.8.2's unpainted tail — what the byte route
/// must reproduce.
///
/// [`sample_rgba`]: super::unpack::sample_rgba
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a test helper over a grid of at most nineteen by five samples"
)]
fn per_sample(
    samples: &super::unpack::Samples,
    palette: Option<&[pdf_render::Color]>,
    data: &[u8],
    (width, height): (usize, usize),
) -> Vec<u8> {
    let bits = usize::try_from(samples.bits).expect("a depth");
    let row_bytes = (width * bits).div_ceil(8);
    let mut expected = Vec::new();
    for y in 0..height {
        let start = (y * row_bytes).min(data.len());
        let row = &data[start..(start + row_bytes).min(data.len())];
        for x in 0..width {
            if x < row.len() * 8 / bits {
                expected.extend_from_slice(&super::unpack::sample_rgba(
                    samples,
                    palette,
                    &mut None,
                    row,
                    x,
                    y * width + x,
                ));
            } else {
                expected.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    expected
}

/// Whether the byte route takes `samples` and answers every width from one sample to past
/// two bytes with the per-sample route's pixels, over rows that end inside a byte (§8.9.3's
/// padding, which no pixel may be read from) and a stream that stops partway into its last
/// row.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a test helper over a grid of at most nineteen by five samples"
)]
fn the_byte_route_matches(
    samples: &super::unpack::Samples,
    palette: Option<&[pdf_render::Color]>,
    what: &str,
) {
    assert!(
        super::unpack::packed_pixels(samples, palette).is_some(),
        "{what} takes the byte route"
    );
    let bits = usize::try_from(samples.bits).expect("a depth");
    for width in 1..=19_usize {
        let height = 5_usize;
        let row_bytes = (width * bits).div_ceil(8);
        let short = row_bytes * (height - 1) + row_bytes.div_ceil(2);
        let data: Vec<u8> = (0..short)
            .map(|index| u8::try_from((index * 89 + 23) % 256).expect("under 256"))
            .collect();
        let tabled = super::unpack::unpack(
            &data,
            u32::try_from(width).expect("small"),
            u32::try_from(height).expect("small"),
            samples,
        )
        .expect("unpacked");
        assert_eq!(
            *tabled,
            *per_sample(samples, palette, &data, (width, height)),
            "{what}, {width} wide"
        );
    }
}

/// ISO 32000-2 §8.9.6.2's stencil through the byte route: under the default `[0 1]` "a sample
/// value of 0 shall mark the page with the current colour, and a 1 shall leave the previous
/// contents unchanged", and `[1 0]` reverses the two — each pixel the per-sample route's, in a
/// current colour that is not opaque (ADR 1557).
#[test]
fn a_stencil_unpacks_a_byte_at_a_time_to_the_per_sample_routes_pixels() {
    let space = super::space::ColourSpace::Mask;
    let into = super::Conversion::device();
    for stated in [vec![], vec![0.0_f32, 1.0], vec![1.0, 0.0]] {
        let decode = super::space::Decode::from_pairs(&stated, &space, 1);
        let samples = super::unpack::Samples {
            bits: 1,
            space: &space,
            decode: &decode,
            colour_key: None,
            fill: pdf_render::Color {
                r: 0.8,
                g: 0.1,
                b: 0.3,
                a: 0.6,
            },
            into: &into,
            matte: None,
        };
        the_byte_route_matches(&samples, None, &format!("a stencil under {stated:?}"));
    }
}

/// ISO 32000-2 §8.9.5.2's `/Decode` on a `DeviceGray` image at one, two and four bits
/// through the byte route: the default, the inverting `[1 0]` and a general pair whose two
/// ends are neither black nor white each give the per-sample route's pixels. A §8.9.6.4
/// colour key keeps the image on the per-sample route, because its test is on the raw sample
/// (ADR 1557).
#[test]
fn a_grey_image_unpacks_a_byte_at_a_time_under_its_decode_array() {
    let space = super::space::ColourSpace::Gray;
    let into = super::Conversion::device();
    for bits in [1, 2, 4] {
        for stated in [vec![], vec![1.0_f32, 0.0], vec![0.2, 0.7]] {
            let decode = super::space::Decode::from_pairs(&stated, &space, bits);
            let samples = super::unpack::Samples {
                bits,
                space: &space,
                decode: &decode,
                colour_key: None,
                fill: pdf_render::Color::BLACK,
                into: &into,
                matte: None,
            };
            the_byte_route_matches(&samples, None, &format!("{bits}-bit grey, {stated:?}"));
            let keyed = super::unpack::Samples {
                colour_key: Some(&[(1, 1)]),
                ..samples
            };
            assert!(super::unpack::packed_pixels(&keyed, None).is_none());
        }
    }
}

/// ISO 32000-2 §8.6.6.3's `Indexed` space through the byte route at each of Table 87's
/// depths to eight, over a table shorter than the depth can index — so that the samples past
/// `hival` meet [`palette`]'s answer for them on both routes — and under an inverting
/// `/Decode` (ADR 1557).
///
/// [`palette`]: super::unpack::palette
#[test]
fn an_indexed_image_unpacks_a_byte_at_a_time_at_every_depth_to_eight() {
    let into = super::Conversion::device();
    for bits in [1, 2, 4, 8] {
        let high = (1_usize << bits) / 2 + 1;
        let lookup: Vec<f32> = (0..=high)
            .flat_map(|entry| {
                let at = f32::from(u8::try_from(entry % 256).expect("under 256")) / 255.0;
                [at, 1.0 - at, 0.5]
            })
            .collect();
        let resolved = ColourSpace::Indexed {
            base: Box::new(ColourSpace::Rgb),
            lookup,
            high,
        };
        let space = super::space::ColourSpace::Resolved(resolved.clone());
        let top = f32::from(u16::try_from((1_u32 << bits) - 1).expect("at most 255"));
        for stated in [vec![], vec![top, 0.0]] {
            let decode = super::space::Decode::from_pairs(&stated, &space, bits);
            let palette = super::unpack::palette(&resolved, bits, &decode, &into, None);
            let samples = super::unpack::Samples {
                bits,
                space: &space,
                decode: &decode,
                colour_key: None,
                fill: pdf_render::Color::BLACK,
                into: &into,
                matte: None,
            };
            the_byte_route_matches(
                &samples,
                Some(&palette),
                &format!("{bits}-bit indexed, {stated:?}"),
            );
        }
    }
}

/// The tabulated inversion of §11.6.5.2's pre-blending writes the per-sample route's pixels:
/// grey and RGB under a `/Decode` that is not the identity, a matte inside and one at the
/// range's edge, every mask value from 0 to 255 met, a row the mask leaves wholly transparent,
/// which the inversion in place writes without its samples (ADR 2348), a mask shorter than the
/// image (whose missing values are 0), and a stream that stops short of its last row (ADR 1457).
#[test]
fn the_matte_table_route_unpacks_the_per_sample_routes_pixels() {
    for (space, stated, matte) in [
        (
            super::space::ColourSpace::Gray,
            vec![1.0_f32, 0.0],
            vec![0.25_f32],
        ),
        (
            super::space::ColourSpace::Rgb,
            vec![0.2, 0.9, 1.0, 0.0, 0.0, 0.5],
            vec![0.0, 1.0, 0.6],
        ),
    ] {
        let decode = super::space::Decode::from_pairs(&stated, &space, 8);
        let into = super::Conversion::device();
        let (width, height) = (37_usize, 9_usize);
        let mut alpha: Vec<u8> = (0..width * height - 5)
            .map(|index| u8::try_from((index * 53 + 7) % 256).expect("under 256"))
            .collect();
        alpha[width..2 * width].fill(0);
        let prematte = super::unpack::Prematte {
            matte: &matte,
            alpha: &alpha,
            opacity: false,
        };
        let samples = super::unpack::Samples {
            bits: 8,
            space: &space,
            decode: &decode,
            colour_key: None,
            fill: pdf_render::Color::BLACK,
            into: &into,
            matte: Some(&prematte),
        };
        let components = space.components();
        let row_bytes = width * components;
        let short = row_bytes * (height - 1) + components * 2 + 1;
        let data: Vec<u8> = (0..short)
            .map(|index| u8::try_from((index * 37 + 11) % 256).expect("under 256"))
            .collect();
        assert!(super::unpack::matted_eight_bit_device_tables(&samples, width, height).is_none());
        let inversions = super::unpack::matted_eight_bit_device_tables(&samples, 256, 256)
            .expect("an image at the floor is tabulated");
        let tabled = super::unpack::unpack_matted_eight_bit_device(
            &data,
            (width, height),
            (row_bytes, components),
            &inversions,
            &alpha,
        );
        let mut expected = Vec::new();
        for y in 0..height {
            let start = (y * row_bytes).min(data.len());
            let row = &data[start..(start + row_bytes).min(data.len())];
            let carried = row.len() / components;
            for x in 0..width {
                if x < carried {
                    expected.extend_from_slice(&super::unpack::sample_rgba(
                        &samples,
                        None,
                        &mut None,
                        row,
                        x,
                        y * width + x,
                    ));
                } else {
                    expected.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        assert_eq!(*tabled, *expected, "{space:?}");
        // The same samples four bytes a pixel, as a `DCTDecode` frame holds them: the rows
        // whose samples and mask values are whole take the fixed-size walk, the last row
        // (short of both) the general one, and every pixel is the per-sample route's.
        let mut framed = Vec::new();
        for pixel in data.chunks_exact(components) {
            framed.extend_from_slice(pixel);
            framed.resize(framed.len() + 4 - components, 0);
        }
        framed.extend_from_slice(&data[data.len() / components * components..]);
        let from_frame = super::unpack::unpack_matted_eight_bit_device(
            &framed,
            (width, height),
            (width * 4, 4),
            &inversions,
            &alpha,
        );
        assert_eq!(*from_frame, *expected, "{space:?}, four bytes a pixel");
        // And a frame that covers its grid under a mask that does, inverted where it lies: the
        // whole rows of the same fixture, every pixel the per-sample route's.
        let whole = width * (height - 1);
        let mut in_place = framed[..whole * 4].to_vec();
        assert!(super::dispatch::invert_matte_in_place(
            &mut in_place,
            (width, height - 1),
            &inversions,
            (&alpha, false),
        ));
        assert_eq!(in_place, expected[..whole * 4], "{space:?}, in place");
        assert!(!super::dispatch::invert_matte_in_place(
            &mut framed.clone(),
            (width, height),
            &inversions,
            (&alpha, false),
        ));
    }
}

/// §11.6.5.2's inversion with the soft mask's opacity written in the same pass is, byte for
/// byte, the inversion followed by the multiplication [`apply_soft_mask`] makes: every
/// mask value from 0 to 255 against every sample value, in grey and in RGB (ADR 1519). The
/// multiplication's `(255 × α + 127) ÷ 255` is `α` exactly, so no rounding is taken or saved.
///
/// [`apply_soft_mask`]: super::soft_mask::apply_soft_mask
#[test]
fn a_matte_inverted_with_its_opacity_is_the_inversion_then_the_multiplication() {
    for (space, matte) in [
        (super::space::ColourSpace::Gray, vec![0.25_f32]),
        (super::space::ColourSpace::Rgb, vec![0.0, 1.0, 0.6]),
    ] {
        let decode = super::space::Decode::from_pairs(&[], &space, 8);
        let into = super::Conversion::device();
        let (width, height) = (256_usize, 256_usize);
        let alpha: Vec<u8> = (0..width * height)
            .map(|index| u8::try_from(index / width).expect("a row under 256"))
            .collect();
        let prematte = super::unpack::Prematte {
            matte: &matte,
            alpha: &alpha,
            opacity: true,
        };
        let samples = super::unpack::Samples {
            bits: 8,
            space: &space,
            decode: &decode,
            colour_key: None,
            fill: pdf_render::Color::BLACK,
            into: &into,
            matte: Some(&prematte),
        };
        let tables = super::unpack::matted_eight_bit_device_tables(&samples, width, height)
            .expect("an image at the floor is tabulated");
        // Each row one mask value, each column one sample value in every component.
        let frame: Vec<u8> = (0..width * height)
            .flat_map(|index| {
                let sample = u8::try_from(index % width).expect("a column under 256");
                [sample, sample.wrapping_add(85), sample.wrapping_add(170), 0]
            })
            .collect();
        let mut fused = frame.clone();
        assert!(super::dispatch::invert_matte_in_place(
            &mut fused,
            (width, height),
            &tables,
            (&alpha, true),
        ));
        let mut inverted = frame;
        assert!(super::dispatch::invert_matte_in_place(
            &mut inverted,
            (width, height),
            &tables,
            (&alpha, false),
        ));
        let mut image = pdf_render::Image {
            width: u32::try_from(width).expect("256"),
            height: u32::try_from(height).expect("256"),
            data: inverted.into(),
            interpolate: false,
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        };
        let plane = super::combine::MaskSamples {
            width: image.width,
            height: image.height,
            data: &alpha,
            held: super::combine::MaskHeld::Plane,
        };
        assert!(super::combine::opacity_multiplied_in_place(
            &mut image, plane
        ));
        assert_eq!(&fused[..], &image.data[..], "{space:?}");
    }
}

/// The combined raster is, pixel for pixel, the nearest sample of each source on the finer
/// grid and their alphas' rounded product — asked of a pair on one grid, which takes the
/// paired walk, and of pairs whose grids differ in either axis or both, which take the
/// per-column one (ADR 1433).
#[test]
fn a_combined_raster_is_its_sources_nearest_samples() {
    let raster = |width: u32, height: u32, seed: usize| pdf_render::Image {
        width,
        height,
        data: (0..(width * height * 4) as usize)
            .map(|index| u8::try_from((index * 53 + seed) % 256).expect("under 256"))
            .collect::<Vec<u8>>()
            .into(),
        interpolate: false,
        sample_alpha: pdf_render::SampleAlpha::Opacity,
        layout: pdf_render::SampleLayout::Rgba,
    };
    for ((iw, ih), (mw, mh)) in [((6, 4), (6, 4)), ((3, 4), (6, 5)), ((7, 2), (2, 9))] {
        let (image, mask) = (raster(iw, ih, 1), raster(mw, mh, 7));
        let combined = super::combine::combine_on_the_finer_grid(
            &image,
            super::combine::MaskSamples::of_raster(&mask),
            |colour, sample| (colour, sample[0]),
        );
        // The same mask held one byte a sample takes the same walk to the same bytes.
        let plane = super::soft_mask::MaskPlane::of_decoded(super::Flattened {
            image: mask.clone(),
            shortfall: None,
        });
        let from_plane =
            super::combine::combine_on_the_finer_grid(&image, plane.samples(), |colour, sample| {
                (colour, sample[0])
            });
        assert_eq!(from_plane.data, combined.data);
        let (width, height) = (iw.max(mw) as usize, ih.max(mh) as usize);
        assert_eq!(
            (combined.width as usize, combined.height as usize),
            (width, height)
        );
        for y in 0..height {
            for x in 0..width {
                let at = ((y * ih as usize / height) * iw as usize + x * iw as usize / width) * 4;
                let mask_at =
                    ((y * mh as usize / height) * mw as usize + x * mw as usize / width) * 4;
                let alpha =
                    (u16::from(image.data[at + 3]) * u16::from(mask.data[mask_at]) + 127) / 255;
                let out = (y * width + x) * 4;
                assert_eq!(
                    combined.data[out..out + 4],
                    [
                        image.data[at],
                        image.data[at + 1],
                        image.data[at + 2],
                        u8::try_from(alpha).expect("a byte")
                    ]
                );
            }
        }
    }
}

/// A worker that was never reached keeps its own variant through the conversion, and every answer
/// of a reached one — a stop, a timeout, the decoder's refusal — stays `Sandboxed` (ADR 2609).
#[test]
fn an_unreached_worker_is_its_own_error() {
    use super::ImageError;
    use pdf_sandbox::SandboxError;
    let unreached = [
        SandboxError::WorkerMissing {
            executable: std::path::PathBuf::from("/nowhere/quorra"),
        },
        SandboxError::Spawn(std::io::Error::from(std::io::ErrorKind::NotFound)),
        SandboxError::WorkerMismatch {
            program: std::path::PathBuf::from("/nowhere/pdf-sandbox-worker"),
            theirs: "a".to_owned(),
            ours: "b".to_owned(),
        },
    ];
    for error in unreached {
        let said = error.to_string();
        assert_eq!(
            ImageError::from(error),
            ImageError::DecoderUnreachable { detail: said }
        );
    }
    let reached = [
        SandboxError::WorkerDied {
            detail: "killed by signal 9".to_owned(),
        },
        SandboxError::TimedOut,
        SandboxError::Stalled {
            after: std::time::Duration::from_secs(300),
        },
        SandboxError::Undecodable {
            detail: "the codestream ends early".to_owned(),
        },
    ];
    for error in reached {
        let said = error.to_string();
        assert_eq!(
            ImageError::from(error),
            ImageError::Sandboxed { detail: said }
        );
    }
}

/// A raster held one byte a sample in `layout`, and its four-byte twin built by the layout's own
/// statement, [`pdf_render::Image::rgba_samples`] (ADR 6453). The samples begin with 0 and 255, so
/// a coverage meets transparent black and its paint whole.
fn one_byte_and_twin(
    width: u32,
    height: u32,
    layout: pdf_render::SampleLayout,
) -> (pdf_render::Image, pdf_render::Image) {
    let held: Vec<u8> = (0..(width as usize).saturating_mul(height as usize))
        .map(|index| match index {
            0 => 0,
            1 => u8::MAX,
            _ => u8::try_from(index.wrapping_mul(53).wrapping_add(11) & 0xFF).expect("under 256"),
        })
        .collect();
    let one_byte = pdf_render::Image {
        width,
        height,
        data: held.into(),
        interpolate: false,
        sample_alpha: pdf_render::SampleAlpha::Shape,
        layout,
    };
    let twin = pdf_render::Image {
        data: one_byte.rgba_samples().into_owned().into(),
        layout: pdf_render::SampleLayout::Rgba,
        ..one_byte.clone()
    };
    (one_byte, twin)
}

/// The two layouts a raster is held one byte a sample in: grey, and a stencil's coverage under a
/// paint whose alpha is partial, so that the coverage's scaling rounds.
const ONE_BYTE_LAYOUTS: [pdf_render::SampleLayout; 2] = [
    pdf_render::SampleLayout::Grey,
    pdf_render::SampleLayout::Coverage {
        paint: [200, 30, 90, 180],
    },
];

/// **A raster held one byte a sample combines as its four-byte twin does**, as the base under a
/// plane and as the mask over a four-byte base, on one grid and on finer grids each way; and a
/// one-byte base is never multiplied in place, having no alpha to write the product into (ADR
/// 6453). The closure reads every byte it is handed, so a sample read at the wrong stride or
/// handed in its one byte rather than its four cannot pass.
#[test]
fn a_one_byte_raster_combines_as_its_twin() {
    use super::combine::{MaskSamples, combine_on_the_finer_grid, opacity_multiplied_in_place};

    let rgba = |(width, height): (u32, u32), seed: usize| pdf_render::Image {
        width,
        height,
        data: (0..(width * height * 4) as usize)
            .map(|index| u8::try_from((index * 29 + seed) % 256).expect("under 256"))
            .collect::<Vec<u8>>()
            .into(),
        interpolate: false,
        sample_alpha: pdf_render::SampleAlpha::Opacity,
        layout: pdf_render::SampleLayout::Rgba,
    };
    let every_byte = |colour: [u8; 3], sample: &[u8]| {
        (colour, sample.iter().copied().fold(0_u8, u8::wrapping_add))
    };
    for layout in ONE_BYTE_LAYOUTS {
        for (base, mask) in [((6, 4), (6, 4)), ((6, 4), (9, 7)), ((9, 7), (6, 4))] {
            let plane = super::soft_mask::MaskPlane::of_decoded(super::Flattened {
                image: rgba(mask, 7),
                shortfall: None,
            });
            let (mut one_byte, twin) = one_byte_and_twin(base.0, base.1, layout);
            assert!(
                !opacity_multiplied_in_place(&mut one_byte, plane.samples()),
                "{layout:?} {base:?}: a one-byte raster is not multiplied where it lies"
            );
            assert_eq!(
                one_byte.layout, layout,
                "{layout:?} {base:?}: left as it was"
            );
            assert_eq!(
                combine_on_the_finer_grid(&one_byte, plane.samples(), every_byte),
                combine_on_the_finer_grid(&twin, plane.samples(), every_byte),
                "{layout:?}: a {base:?} base under a {mask:?} plane"
            );

            let (one_byte, twin) = one_byte_and_twin(mask.0, mask.1, layout);
            let base = rgba(base, 1);
            assert_eq!(
                combine_on_the_finer_grid(&base, MaskSamples::of_raster(&one_byte), every_byte),
                combine_on_the_finer_grid(&base, MaskSamples::of_raster(&twin), every_byte),
                "{layout:?}: a {mask:?} raster mask"
            );
        }
    }
}

/// **A short raster held one byte a sample is completed to the pixels its twin is completed
/// to**: a coverage with coverages of zero, transparent black as an unpainted four-byte sample is,
/// and a grey raster as four bytes a sample, since its layout states every sample opaque and the
/// rows the stream never carried are unpainted (§7.3.8.2, ADR 5877, ADR 6453).
#[test]
fn a_short_one_byte_raster_is_completed_as_its_twin() {
    let completed = |image| {
        let parts = super::Parts {
            picture: super::Picture::Complete(image),
            shortfall: None,
            contradiction: None,
            stated_height: Some(7),
            within: None,
            told: Vec::new(),
            coarse: false,
        };
        match parts.completed().picture {
            super::Picture::Complete(image) | super::Picture::Masked { base: image, .. } => image,
        }
    };
    for layout in ONE_BYTE_LAYOUTS {
        let (one_byte, twin) = one_byte_and_twin(5, 3, layout);
        let (one_byte, twin) = (completed(one_byte), completed(twin));
        assert!(
            one_byte.is_consistent(),
            "{layout:?}: {} bytes",
            one_byte.data.len()
        );
        assert_eq!((one_byte.width, one_byte.height), (twin.width, twin.height));
        assert_eq!(one_byte.rgba_samples(), twin.rgba_samples(), "{layout:?}");
    }
}

/// ADR 6605's writers: unpacks `data` in four bytes and as one, holds the two to the same pixels
/// byte for byte, and answers the layout the one-byte route chose.
fn written_beside_its_twin(
    data: &[u8],
    (width, height): (u32, u32),
    samples: &super::unpack::Samples,
) -> pdf_render::SampleLayout {
    let image = |one_byte: bool| {
        let raster = super::unpack::unpack_into(data, (width, height), samples, one_byte)
            .expect("the samples unpack");
        pdf_render::Image {
            width,
            height,
            data: raster.data,
            layout: raster.layout,
            interpolate: false,
            sample_alpha: pdf_render::SampleAlpha::Shape,
        }
    };
    let (four, one) = (image(false), image(true));
    assert_eq!(four.layout, pdf_render::SampleLayout::Rgba);
    assert!(
        one.is_consistent(),
        "{:?}: {} bytes",
        one.layout,
        one.data.len()
    );
    assert_eq!(one.rgba_samples(), four.rgba_samples(), "{:?}", one.layout);
    one.layout
}

/// Three rows of every byte value, as many samples a row as 256 bytes hold at `bits`.
fn every_byte(bits: u32) -> (Vec<u8>, (u32, u32)) {
    let row: Vec<u8> = (0..=u8::MAX).collect();
    let width = 2048_u32.checked_div(bits).expect("a depth is never zero");
    (row.repeat(3), (width, 3))
}

/// The samples of an image in `space`, painted into the device, with no key, matte or paint.
fn plain<'a>(
    space: &'a super::space::ColourSpace,
    decode: &'a super::space::Decode,
    into: &'a super::Conversion,
    bits: u32,
) -> super::unpack::Samples<'a> {
    super::unpack::Samples {
        bits,
        space,
        decode,
        colour_key: None,
        fill: pdf_render::Color::BLACK,
        into,
        matte: None,
    }
}

/// The layout `space`'s route writes at `bits` under its default `/Decode`, held to its twin.
fn layout_written(space: &super::space::ColourSpace, bits: u32) -> pdf_render::SampleLayout {
    let into = super::Conversion::device();
    let decode = super::space::Decode::from_pairs(&[], space, bits);
    let (data, grid) = every_byte(bits);
    written_beside_its_twin(&data, grid, &plain(space, &decode, &into, bits))
}

/// ISO 32000-2 §8.6.4.2: a `DeviceGray` sample is a level of grey, so its route writes one byte at
/// each of Table 87's depths and under any `/Decode` (ADR 6605) — the eight-bit default a copy of
/// the data's own bytes, sixteen bits by construction rather than by a table.
#[test]
fn device_grey_is_written_one_byte_at_every_depth() {
    let space = super::space::ColourSpace::Gray;
    let into = super::Conversion::device();
    for bits in [1, 2, 4, 8, 16] {
        for stated in [vec![], vec![1.0_f32, 0.0], vec![0.2, 0.7]] {
            let decode = super::space::Decode::from_pairs(&stated, &space, bits);
            let (data, grid) = every_byte(bits);
            assert_eq!(
                written_beside_its_twin(&data, grid, &plain(&space, &decode, &into, bits)),
                pdf_render::SampleLayout::Grey,
                "{bits}-bit grey under {stated:?}"
            );
        }
    }
}

/// §8.6.5.2: in a `CalGray` space "A represents the gray component of a calibrated gray space",
/// mapped onto the space's own white point scaled, so the clause makes every level a grey, and the
/// conversion writes each as one (ADR 7021). Whether a level *answers* one is still the table's to
/// say (ADR 6605), and every level does: a one-bit image's two levels and an eight-bit image's 256,
/// under a D65 white and gamma 2.2 and under a D50 white and gamma 1.0, so both are written one byte.
#[test]
fn cal_grey_is_written_one_byte_exactly_where_its_levels_answer_grey() {
    let into = super::Conversion::device();
    for (white, gamma) in [([0.9505, 1.0, 1.089], 2.2), ([0.9642, 1.0, 0.8249], 1.0)] {
        let resolved = ColourSpace::CalGray {
            white,
            black: [0.0; 3],
            gamma,
        };
        let answers: Vec<[u8; 4]> = (0..=u8::MAX)
            .map(|level| {
                let colour = into.paint(&resolved, &[f32::from(level) / 255.0]);
                let channel = super::convert::channel;
                [
                    channel(colour.r),
                    channel(colour.g),
                    channel(colour.b),
                    u8::MAX,
                ]
            })
            .collect();
        let space = super::space::ColourSpace::Resolved(resolved);
        assert_eq!(
            layout_written(&space, 1),
            pdf_render::SampleLayout::Grey,
            "one-bit CalGray, white {white:?}, gamma {gamma}"
        );
        assert!(
            super::layout::neutral_levels(&answers).is_some(),
            "every level a grey, white {white:?}, gamma {gamma}"
        );
        assert_eq!(
            layout_written(&space, 8),
            pdf_render::SampleLayout::Grey,
            "white {white:?}, gamma {gamma}"
        );
    }
}

/// §8.6.5.5: a one-component `ICCBased` space is written one byte where its profile's every level
/// answers a grey — the monochrome display profile `pdf-colour` writes, whose curve multiplies the
/// connection space's white — and in four bytes where one level does not: Table 65's `/Alternate`
/// "may be any valid colour space (except a Pattern colour space) that has the number of
/// components specified by N", and an `Indexed` one of red and blue is such a space.
#[test]
fn an_icc_space_is_written_one_byte_only_where_every_level_is_grey() {
    let profile = crate::icc::Profile::parse(&crate::colour::srgb_grey_profile())
        .expect("the grey profile parses");
    let grey = super::space::ColourSpace::Resolved(ColourSpace::Icc {
        profile: std::sync::Arc::new(profile),
    });
    assert_eq!(layout_written(&grey, 8), pdf_render::SampleLayout::Grey);
    let coloured = super::space::ColourSpace::Resolved(ColourSpace::IccAlternate {
        range: std::sync::Arc::from([(0.0_f32, 1.0_f32)]),
        alternate: Box::new(ColourSpace::Indexed {
            base: Box::new(ColourSpace::Rgb),
            lookup: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            high: 1,
        }),
    });
    assert_eq!(layout_written(&coloured, 1), pdf_render::SampleLayout::Rgba);
}

/// §8.6.6.3: an `Indexed` sample is the palette entry it names, so a palette of greys is written
/// one byte and one entry off the neutral axis keeps the image in four.
#[test]
fn an_indexed_space_is_written_one_byte_only_where_its_palette_is_grey() {
    let indexed = |lookup: Vec<f32>| {
        super::space::ColourSpace::Resolved(ColourSpace::Indexed {
            base: Box::new(ColourSpace::Rgb),
            high: lookup.len() / 3 - 1,
            lookup,
        })
    };
    let greys = indexed(vec![0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0]);
    let one_colour = indexed(vec![0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 1.0, 0.0]);
    for bits in [2, 8] {
        assert_eq!(layout_written(&greys, bits), pdf_render::SampleLayout::Grey);
        assert_eq!(
            layout_written(&one_colour, bits),
            pdf_render::SampleLayout::Rgba
        );
    }
}

/// §8.9.6.2: a stencil's two answers are its paint and nothing, so it is written as its coverage
/// of the paint, under either sense of `/Decode`, through a translucent paint, and where its data
/// stops short, whose unpainted samples a coverage of zero states.
#[test]
fn a_stencil_is_written_as_its_coverage() {
    let space = super::space::ColourSpace::Mask;
    let into = super::Conversion::device();
    let (data, grid) = every_byte(1);
    for stated in [vec![], vec![1.0_f32, 0.0]] {
        let decode = super::space::Decode::from_pairs(&stated, &space, 1);
        let samples = super::unpack::Samples {
            fill: pdf_render::Color {
                r: 0.8,
                g: 0.1,
                b: 0.3,
                a: 0.6,
            },
            ..plain(&space, &decode, &into, 1)
        };
        for carried in [data.len(), 300] {
            let data = data.get(..carried).expect("a prefix of the rows");
            assert!(
                matches!(
                    written_beside_its_twin(data, grid, &samples),
                    pdf_render::SampleLayout::Coverage { .. }
                ),
                "{stated:?}, {carried} bytes"
            );
        }
    }
}

/// §8.9.6.4's colour key clears the alpha of the samples it masks, and §7.3.8.2's short stream
/// leaves the samples past its data unpainted: an opaque grey byte states neither, so either keeps
/// a `DeviceGray` image in four bytes.
#[test]
fn a_colour_key_or_a_short_row_keeps_a_grey_image_in_four_bytes() {
    let space = super::space::ColourSpace::Gray;
    let into = super::Conversion::device();
    let decode = super::space::Decode::from_pairs(&[], &space, 8);
    let (data, grid) = every_byte(8);
    let keyed = super::unpack::Samples {
        colour_key: Some(&[(10, 20)]),
        ..plain(&space, &decode, &into, 8)
    };
    assert_eq!(
        written_beside_its_twin(&data, grid, &keyed),
        pdf_render::SampleLayout::Rgba
    );
    let short = data.get(..data.len() - 100).expect("a prefix of the rows");
    assert_eq!(
        written_beside_its_twin(short, grid, &plain(&space, &decode, &into, 8)),
        pdf_render::SampleLayout::Rgba
    );
}

/// Table 143 requires a soft mask's `/ColorSpace` to be `DeviceGray`, and a mask stating none
/// breaks the row as a mask stating `/CalGray` does: it still supplies one number per sample, which
/// §11.6.5.2 reads as the image's opacity, so it is applied and the departure named (ADR 1268,
/// ADR 9484) rather than the image drawn opaque.
#[test]
fn a_soft_mask_stating_no_colour_space_is_read_as_its_values() {
    let document = image_file(
        "/Width 2 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /SMask 4 0 R",
        &[255, 0, 0, 0, 0, 255],
        &[("/Width 2 /Height 1 /BitsPerComponent 8", &[0x00, 0xFF])],
    );
    let object = document.get(pdf_syntax::ObjectId::new(3, 0));
    let stream = object.as_stream().expect("object 3 is the image");
    let decoded = crate::image::decode(
        &document,
        stream,
        &pdf_syntax::Dictionary::new(),
        pdf_render::Color::BLACK,
        &crate::colour::Conversion::device(),
    )
    .expect("the image decodes");
    assert_eq!(decoded.image.layout, pdf_render::SampleLayout::Rgba);
    let alpha: Vec<u8> = decoded
        .image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect();
    assert_eq!(alpha, [0, 255]);
    let said = super::soft_mask::unapplied_soft_mask(
        &document,
        &stream.dict,
        &pdf_syntax::Dictionary::new(),
    )
    .unwrap_or_default();
    assert!(
        said.contains("/SMask states no colour space where Table 143 requires DeviceGray"),
        "{said}"
    );
}

/// A one-object image file: the image is object 3, under `entries`, and `more` are objects 4 on.
fn image_file(entries: &str, data: &[u8], more: &[(&str, &[u8])]) -> pdf_syntax::Document {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = vec![file.len()];
    file.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    offsets.push(file.len());
    file.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
    for (number, (dict, bytes)) in std::iter::once((entries, data))
        .chain(more.iter().copied())
        .enumerate()
    {
        offsets.push(file.len());
        file.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Type /XObject /Subtype /Image {dict} /Length {} >>\nstream\n",
                number.saturating_add(3),
                bytes.len()
            )
            .as_bytes(),
        );
        file.extend_from_slice(bytes);
        file.extend_from_slice(b"\nendstream\nendobj\n");
    }
    let at = file.len();
    file.extend_from_slice(
        format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            offsets.len().saturating_add(1)
        )
        .as_bytes(),
    );
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n",
            offsets.len().saturating_add(1)
        )
        .as_bytes(),
    );
    pdf_syntax::Document::open(file).expect("the fixture opens")
}

/// The layout `decode` gives the image of [`image_file`]'s fixture.
fn decoded_layout(document: &pdf_syntax::Document) -> pdf_render::SampleLayout {
    let object = document.get(pdf_syntax::ObjectId::new(3, 0));
    let stream = object.as_stream().expect("object 3 is the image");
    crate::image::decode(
        document,
        stream,
        &pdf_syntax::Dictionary::new(),
        pdf_render::Color::BLACK,
        &crate::colour::Conversion::device(),
    )
    .expect("the image decodes")
    .image
    .layout
}

/// What the image dictionary asks after the samples decides whether they may be one byte
/// (`layout::alpha_left_alone`): a grey image alone and a stencil are, and a grey image under
/// §8.9.6.4's colour key, §8.9.6.3's stencil or §11.6.5.2's soft mask, each of which writes its
/// alpha, is not (ADR 6605).
#[test]
fn a_mask_that_writes_the_alpha_keeps_four_bytes() {
    let rows: Vec<u8> = (0..40_u8).map(|index| index.wrapping_mul(53)).collect();
    let grey = "/Width 8 /Height 5 /BitsPerComponent 8 /ColorSpace /DeviceGray";
    let stencil = "/Width 8 /Height 5 /ImageMask true";
    let alone = image_file(grey, &rows, &[]);
    assert_eq!(decoded_layout(&alone), pdf_render::SampleLayout::Grey);
    assert!(matches!(
        decoded_layout(&image_file(stencil, &rows[..5], &[])),
        pdf_render::SampleLayout::Coverage { .. }
    ));
    let keyed = image_file(&format!("{grey} /Mask [0 100]"), &rows, &[]);
    assert_eq!(decoded_layout(&keyed), pdf_render::SampleLayout::Rgba);
    let explicit = image_file(
        &format!("{grey} /Mask 4 0 R"),
        &rows,
        &[(stencil, &rows[..5])],
    );
    assert_eq!(decoded_layout(&explicit), pdf_render::SampleLayout::Rgba);
    let soft = image_file(&format!("{grey} /SMask 4 0 R"), &rows, &[(grey, &rows)]);
    assert_eq!(decoded_layout(&soft), pdf_render::SampleLayout::Rgba);
}

/// A frame's case: the image's colour entries, the frame, the objects from 4 on, and whether the
/// frame is written one byte a sample.
type FrameCase<'a> = (&'a str, &'a [u8], &'a [(&'a str, &'a [u8])], bool);

/// §7.4.8's grey frame through `dct::grey_frame`: written one byte under each space the table
/// admits, and the same pixels as the four-byte route's conversion of the decoder's three equal
/// channels; a frame of three components under a grey dictionary goes the four-byte way.
#[test]
fn a_grey_frame_is_written_one_byte_as_its_twin() {
    let grey: &[u8] = include_bytes!("../../tests/cut/grey.jpg");
    let colour: &[u8] = include_bytes!("../../tests/cut/hv.jpg");
    let frame = "/Width 48 /Height 200 /BitsPerComponent 8 /Filter /DCTDecode";
    let profile = crate::colour::srgb_grey_profile();
    let calibrated = "/ColorSpace [/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 2.2 >>]";
    let cases: [FrameCase<'_>; 6] = [
        ("/ColorSpace /DeviceGray", grey, &[], true),
        ("/ColorSpace /DeviceGray /Decode [1 0]", grey, &[], true),
        (
            "/ColorSpace [/ICCBased 4 0 R]",
            grey,
            &[("/N 1", &profile)],
            true,
        ),
        // §8.6.5.2 makes every level a grey, and each is written as one (ADR 7021).
        (calibrated, grey, &[], true),
        (
            "/ColorSpace [/Indexed /DeviceRGB 1 <0000FF FF0000>]",
            grey,
            &[],
            false,
        ),
        ("/ColorSpace /DeviceGray", colour, &[], false),
    ];
    let into = crate::colour::Conversion::device();
    for (space, data, more, one_byte) in cases {
        let document = image_file(&format!("{frame} {space}"), data, more);
        let object = document.get(pdf_syntax::ObjectId::new(3, 0));
        let stream = object.as_stream().expect("object 3 is the image");
        let source = document.image_stream(stream).expect("the image's stream");
        let resources = pdf_syntax::Dictionary::new();
        let at = super::space::Dictionaries {
            document: &document,
            dict: &stream.dict,
            resources: &resources,
        };
        let image = |allowed: bool| {
            let painting = super::unpack::Painting {
                is_mask: false,
                fill: pdf_render::Color::BLACK,
                colour_key: None,
                into: &into,
                matte: None,
                whole_grid: false,
                one_byte: allowed,
                window: None,
                detail: super::Detail::Whole,
            };
            let samples =
                super::dct::decode_dct(at, &source, (48, 200), painting, super::InFlight::Alone)
                    .expect("the frame decodes");
            pdf_render::Image {
                width: samples.grid.0,
                height: samples.grid.1,
                data: samples.samples,
                layout: samples.layout,
                interpolate: false,
                sample_alpha: pdf_render::SampleAlpha::Shape,
            }
        };
        let (four, one) = (image(false), image(true));
        assert_eq!(four.layout, pdf_render::SampleLayout::Rgba, "{space}");
        let expected = if one_byte {
            pdf_render::SampleLayout::Grey
        } else {
            pdf_render::SampleLayout::Rgba
        };
        assert_eq!(one.layout, expected, "{space}");
        assert!(one.is_consistent(), "{space}");
        assert_eq!(one.rgba_samples(), four.rgba_samples(), "{space}");
    }
}

/// `rows` scan lines of ITU-T T.6 (`/K -1`) coding that are each white from end to end, under a
/// reference line that is white too: each line is one vertical-mode code `V0` (T.6 Table 1, the
/// single bit 1), because `a1` and `b1` both sit at the line's end. Eight lines a byte.
fn white_group_4_lines(rows: usize) -> Vec<u8> {
    vec![0xFF; rows.div_ceil(8)]
}

/// [`super::decode_parts`] of [`image_file`]'s image, under a black fill.
fn parts_of(document: &pdf_syntax::Document) -> Result<super::Parts, super::ImageError> {
    let object = document.get(pdf_syntax::ObjectId::new(3, 0));
    let stream = object.as_stream().expect("object 3 is the image");
    super::decode_parts(
        document,
        stream,
        &pdf_syntax::Dictionary::new(),
        pdf_render::Color::BLACK,
        &crate::colour::Conversion::device(),
        &mut super::cache::MaskCache::default(),
    )
}

/// A side of 16 400 samples, so the grid (268 960 000) is just past `MAX_SAMPLES` (2^28).
const PAST_THE_BUDGET: u32 = 16_400;

/// ADR 6669: a bilevel image past the sample budget is drawn from the mean of each 2 × 2 square
/// of its samples, one byte a sample, and the page says so; §8.9.5.2's `/Decode` decides the two
/// levels the mean lies between, and §8.9.6.2 makes an image mask's mean a coverage of the paint.
#[test]
fn a_bilevel_image_past_the_budget_is_drawn_reduced_and_said_to_be() {
    let side = PAST_THE_BUDGET;
    let lines = white_group_4_lines(side as usize);
    let ccitt = format!(
        "/Width {side} /Height {side} /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} >>"
    );
    let reduced = side / 2;
    // White is the bit 1 under Table 11's default `/BlackIs1 false`: a grey image's level 1, and
    // under `/Decode [1 0]` its level 0 and a stencil's paint.
    for (entries, layout, level) in [
        (
            "/ColorSpace /DeviceGray /BitsPerComponent 1",
            pdf_render::SampleLayout::Grey,
            255,
        ),
        (
            "/ColorSpace /DeviceGray /BitsPerComponent 1 /Decode [1 0]",
            pdf_render::SampleLayout::Grey,
            0,
        ),
        (
            "/ImageMask true /Decode [1 0]",
            pdf_render::SampleLayout::Coverage {
                paint: [0, 0, 0, 255],
            },
            255,
        ),
        (
            "/ImageMask true",
            pdf_render::SampleLayout::Coverage {
                paint: [0, 0, 0, 255],
            },
            0,
        ),
    ] {
        let document = image_file(&format!("{ccitt} {entries}"), &lines, &[]);
        let parts = parts_of(&document).expect("drawn reduced");
        let sentence = parts.shortfall.clone().expect("the reduction is said");
        assert!(sentence.contains("2 x 2"), "{sentence}");
        assert_eq!(parts.stated_height, None);
        let super::Picture::Complete(image) = parts.picture else {
            panic!("{entries}: a picture with nothing to pair")
        };
        assert_eq!((image.width, image.height), (reduced, reduced), "{entries}");
        assert_eq!(image.layout, layout, "{entries}");
        assert_eq!(image.data.len(), (reduced as usize).pow(2), "{entries}");
        assert!(image.data.iter().all(|&byte| byte == level), "{entries}");
    }
}

/// A decode that ends with its data short of the grid keeps the squares it delivered whole and
/// places them in the top of the unit square (`Parts::stated_height`), the rest unpainted.
#[test]
fn a_reduced_image_that_stops_short_keeps_its_whole_squares() {
    let side = PAST_THE_BUDGET;
    let document = image_file(
        &format!(
            "/Width {side} /Height {side} /ColorSpace /DeviceGray /BitsPerComponent 1 \
             /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} >>"
        ),
        &white_group_4_lines(side as usize / 2),
        &[],
    );
    let parts = parts_of(&document).expect("drawn reduced");
    assert_eq!(parts.stated_height, Some(side / 2));
    let super::Picture::Complete(image) = &parts.picture else {
        panic!("a picture with nothing to pair")
    };
    assert_eq!((image.width, image.height), (side / 2, side / 4));
    assert!(image.data.iter().all(|&byte| byte == 255));
}

/// The reduction is for an image with nothing to pair by position and two levels that are greys
/// or a stencil's; one with a colour key past the budget keeps its refusal, and one within the
/// budget is drawn on its own grid with nothing said.
#[test]
fn a_bilevel_image_the_reduction_does_not_reach_is_drawn_as_before() {
    let side = PAST_THE_BUDGET;
    let keyed = image_file(
        &format!(
            "/Width {side} /Height {side} /ColorSpace /DeviceGray /BitsPerComponent 1 /Mask [0 0] \
             /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} >>"
        ),
        &white_group_4_lines(side as usize),
        &[],
    );
    assert!(matches!(
        parts_of(&keyed),
        Err(super::ImageError::TooLarge {
            not_reduced: Some(why),
            ..
        }) if why.contains("colour-key /Mask (§8.9.6.4)")
    ));
    let within = image_file(
        "/Width 64 /Height 64 /ColorSpace /DeviceGray /BitsPerComponent 1 \
         /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns 64 >>",
        &white_group_4_lines(64),
        &[],
    );
    let parts = parts_of(&within).expect("drawn");
    assert_eq!(parts.shortfall, None);
    let super::Picture::Complete(image) = parts.picture else {
        panic!("a picture with nothing to pair")
    };
    assert_eq!((image.width, image.height), (64, 64));
}

/// ADR 6733: an image past the budget whose `/Columns` is its `/Width` rounded up to a byte, as
/// Table 11 lets it be, is drawn reduced over its own `/Width` samples a line: ⌈16 395 ÷ 2⌉ squares
/// across, the last of them one column wide, and none of them holding the filter's padding.
#[test]
fn a_padded_bilevel_image_past_the_budget_is_reduced_over_its_own_width() {
    let (width, columns) = (PAST_THE_BUDGET - 5, PAST_THE_BUDGET);
    let height = PAST_THE_BUDGET + 8;
    let document = image_file(
        &format!(
            "/Width {width} /Height {height} /ColorSpace /DeviceGray /BitsPerComponent 1 \
             /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {columns} >>"
        ),
        &white_group_4_lines(height as usize),
        &[],
    );
    let parts = parts_of(&document).expect("drawn reduced");
    let sentence = parts.shortfall.clone().expect("the reduction is said");
    assert!(
        sentence.contains(&format!("its {width}x{height} samples")),
        "{sentence}"
    );
    assert!(sentence.contains("8198x8204 in all"), "{sentence}");
    let super::Picture::Complete(image) = parts.picture else {
        panic!("a picture with nothing to pair")
    };
    assert_eq!((image.width, image.height), (width.div_ceil(2), height / 2));
    assert_eq!(image.data.len(), 8198 * 8204);
    assert!(image.data.iter().all(|&byte| byte == 255));
}

/// ADR 6734: an image past the budget paired with a stencil `/Mask` or an `/SMask` keeps its
/// refusal, and the refusal names the entry and the clause that pairs it: a mean of the image's
/// samples drawn under a mask needs each square's pairs of samples, which the worker does not count.
#[test]
fn a_bilevel_image_past_the_budget_under_a_mask_is_refused_by_name() {
    let side = PAST_THE_BUDGET;
    let lines = white_group_4_lines(side as usize);
    let ccitt = format!(
        "/Width {side} /Height {side} /ColorSpace /DeviceGray /BitsPerComponent 1 \
         /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} >>"
    );
    let mask = format!(
        "/Width {side} /Height {side} /ImageMask true \
         /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} >>"
    );
    let soft = format!(
        "/Width {side} /Height {side} /ColorSpace /DeviceGray /BitsPerComponent 1 \
         /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {side} >>"
    );
    for (entry, more, named) in [
        ("/Mask 4 0 R", mask.as_str(), "its /Mask (§8.9.6.3)"),
        ("/SMask 4 0 R", soft.as_str(), "an /SMask (§11.6.5.2)"),
    ] {
        let document = image_file(
            &format!("{ccitt} {entry}"),
            &lines,
            &[(more, lines.as_slice())],
        );
        let refused = parts_of(&document).map(|_| ());
        assert!(
            matches!(
                &refused,
                Err(super::ImageError::TooLarge {
                    not_reduced: Some(why),
                    ..
                }) if why.contains(named)
            ),
            "{entry}: {refused:?}"
        );
        assert!(
            refused
                .as_ref()
                .is_err_and(|error| error.to_string().contains(", and is not drawn reduced: ")),
            "{entry}: {refused:?}"
        );
    }
}

/// Whether `document`'s log holds `model/image-depth-contradicts-codec`.
fn depth_contradiction_logged(document: &pdf_syntax::Document) -> bool {
    document
        .repairs()
        .iter()
        .any(|repair| repair.class.name == crate::repair::IMAGE_DEPTH_CONTRADICTS_CODEC.name)
}

/// ADR 8670: §8.9.5.1's Table 87 asks `/BitsPerComponent` to "be consistent with the size of the
/// data samples that the filter delivers", and fixes that size for three codecs — one bit for
/// `CCITTFaxDecode` and `JBIG2Decode`, eight for `DCTDecode`. The codec's depth is what the
/// samples are, so a stated depth that contradicts it is logged, and the twin stating the codec's
/// own depth logs nothing (trap 8).
#[test]
fn a_depth_the_codec_contradicts_is_recorded() {
    let lines = white_group_4_lines(16);
    let ccitt = "/Width 16 /Height 16 /ColorSpace /DeviceGray /Filter /CCITTFaxDecode \
                 /DecodeParms << /K -1 /Columns 16 >>";
    for (stated, logged) in [
        ("/BitsPerComponent 8", true),
        ("/BitsPerComponent 1", false),
    ] {
        let document = image_file(&format!("{ccitt} {stated}"), &lines, &[]);
        parts_of(&document).expect("the bilevel image decodes");
        assert_eq!(
            depth_contradiction_logged(&document),
            logged,
            "a CCITTFaxDecode image stating {stated}"
        );
    }

    // A `DCTDecode` frame's samples are eight bits whatever the entry says, so a colour key over
    // them is bounded by 255 rather than by the stated four bits' 15.
    let grey: &[u8] = include_bytes!("../../tests/cut/grey.jpg");
    let frame = "/Width 48 /Height 200 /ColorSpace /DeviceGray /Filter /DCTDecode /Mask [0 255]";
    for (stated, logged) in [
        ("/BitsPerComponent 4", true),
        ("/BitsPerComponent 8", false),
    ] {
        let document = image_file(&format!("{frame} {stated}"), grey, &[]);
        let object = document.get(pdf_syntax::ObjectId::new(3, 0));
        let stream = object.as_stream().expect("object 3 is the image");
        assert_eq!(
            super::unapplied_mask(&document, stream, &pdf_syntax::Dictionary::new()),
            None,
            "a DCTDecode image stating {stated} keys its 8-bit samples"
        );
        parts_of(&document).expect("the frame decodes");
        assert_eq!(
            depth_contradiction_logged(&document),
            logged,
            "a DCTDecode image stating {stated}"
        );
    }
}
