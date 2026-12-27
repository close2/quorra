//! Fuzzes the parent's reading of the image worker's reply: `pdf_sandbox`'s response header and
//! payload parsers, over bytes a compromised worker chose (review 2307, S12).
//!
//! **The parent is not confined, and the worker that writes to it has read a hostile image.**
//! `jbig2` and `jpx` call `decode_here`, which runs the decoders and hands the answer back as a
//! value, so the wire between the worker and the parent — the header's five bytes, the payload's
//! derived lengths, the shared region's bulk — is not on their path. [`pdf_sandbox::in_process`]'s
//! `decode_response` runs the parent's own `parse_response_header` and `parse_response`, or
//! `region_length` and `parse_response_with` for an answer in the region, on bytes given inline.
//!
//! The input is the header's first byte (a status, and [`IN_REGION`]'s top bit), a count of
//! eight-byte units of the region, that region, and the payload, whose length the header then
//! states — the stated length is the one thing a pipe read hands the parent for free, so it is
//! always honest here and a mismatch is a refusal the parent never reaches. Beyond never panicking
//! — overflow checks stay on in this profile — three properties:
//!
//! - **What decodes once decodes again to the same.**
//! - **Every length the answer states is recomputed from the bytes** (the module doc of
//!   `protocol`): a bilevel answer's rows are `ceil(width / 8)` bytes each, as many as the height,
//!   or one byte for each square of a reduced grid,
//!   with `concealed` no more than `delivered` and `delivered` no more than the height; a raster's
//!   samples are `width × height × channels` fields of the precision's width, with a precision in
//!   `1..=MAX_PRECISION`, a stated grid no smaller than the raster and one depth a channel or
//!   none; a `DCTDecode` answer's samples are four bytes a pixel, or one for a luminance plane; an
//!   encode's answer runs from SOI to EOI.
//! - **A worker's sentence reaches no terminal**: an error's detail and a bilevel answer's
//!   shortfall hold no character `untrusted::escaped` names, and are at most `SENTENCE_BYTES`.
//!
//! The worker's own encoder (`encode_response`) is compiled for tests alone on Linux, so the
//! decode, encode, decode round trip is `protocol`'s unit tests'.

#![no_main]
use libfuzzer_sys::fuzz_target;
use pdf_sandbox::in_process::decode_response;
use pdf_sandbox::untrusted::{SENTENCE_BYTES, escaped};
use pdf_sandbox::{Decoded, MAX_PRECISION, Raster, SandboxError};

/// The bytes of a region one unit of the count stands for.
const UNIT: usize = 8;

fuzz_target!(|data: &[u8]| {
    let Some((&[status, units], rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let region_len = (usize::from(units) * UNIT).min(rest.len());
    let (region, payload) = rest.split_at(region_len);
    let mut header = vec![status];
    header.extend_from_slice(
        &u32::try_from(payload.len())
            .unwrap_or(u32::MAX)
            .to_be_bytes(),
    );

    let answer = decode_response(&header, payload, region);
    assert_eq!(
        format!("{answer:?}"),
        format!("{:?}", decode_response(&header, payload, region)),
        "the same answer read twice read differently"
    );
    match answer {
        Err(SandboxError::Undecodable { detail }) => {
            assert!(
                !detail.chars().any(escaped),
                "a sentence carried a control character"
            );
            assert!(detail.len() <= SENTENCE_BYTES, "a sentence past its bound");
        }
        Err(_) => {}
        Ok(Decoded::Bilevel(image)) => {
            // Packed rows of the filter's grid, or one byte for each square of a reduced one.
            let (row, rows) = if image.reduction > 1 {
                (
                    image.width.div_ceil(image.reduction),
                    image.height.div_ceil(image.reduction),
                )
            } else {
                (image.width.div_ceil(8), image.height)
            };
            assert_eq!(
                u64::try_from(image.rows.len()).ok(),
                u64::from(row).checked_mul(u64::from(rows)),
                "the rows are not the grid's"
            );
            assert!(image.width > 0 && image.height > 0, "an empty grid");
            assert!(
                image.delivered <= image.height,
                "more rows delivered than the grid holds"
            );
            assert!(
                image.concealed <= image.delivered,
                "more rows concealed than delivered"
            );
            if let Some(stopped) = &image.stopped_by {
                assert!(
                    !stopped.chars().any(escaped),
                    "a shortfall carried a control character"
                );
                assert!(
                    stopped.len() <= SENTENCE_BYTES,
                    "a shortfall past its bound"
                );
            }
        }
        Ok(Decoded::Raster(raster)) => check_raster(&raster),
        Ok(Decoded::Dct(jpeg)) => {
            assert!(
                jpeg.len() >= 4 && jpeg.starts_with(&[0xFF, 0xD8]) && jpeg.ends_with(&[0xFF, 0xD9]),
                "an encode's answer does not run from SOI to EOI"
            );
        }
        Ok(Decoded::Jpeg(jpeg)) => {
            let pixels = u64::from(jpeg.grid.0).saturating_mul(u64::from(jpeg.grid.1));
            let length = u64::try_from(jpeg.samples.len()).ok();
            assert!(
                length == Some(pixels.saturating_mul(4))
                    || (jpeg.components == 1 && length == Some(pixels)),
                "a frame's samples are not its grid's"
            );
            assert!(matches!(jpeg.components, 1 | 3 | 4));
            assert!((1..=4).contains(&jpeg.stated_components));
        }
    }
});

/// What a raster answer's lengths must come to.
fn check_raster(raster: &Raster) {
    assert!(raster.width > 0 && raster.height > 0, "an empty grid");
    assert!(
        raster.stated_width >= raster.width && raster.stated_height >= raster.height,
        "a stated grid smaller than the raster"
    );
    assert!(
        (1..=MAX_PRECISION).contains(&raster.precision),
        "a precision no decoder here produces"
    );
    assert!(raster.components != 0, "a raster with no colour components");
    let channels = usize::from(raster.components).saturating_add(usize::from(raster.has_opacity));
    assert!(
        raster.depths.is_empty() || raster.depths.len() == channels,
        "depths that are neither none nor one a channel"
    );
    let expected = u64::from(raster.width)
        .checked_mul(u64::from(raster.height))
        .and_then(|pixels| pixels.checked_mul(channels as u64))
        .and_then(|fields| fields.checked_mul(Raster::field_bytes(raster.precision) as u64));
    assert_eq!(
        u64::try_from(raster.data.len()).ok(),
        expected,
        "the samples are not width x height x channels fields"
    );
}
