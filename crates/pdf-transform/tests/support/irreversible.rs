//! A deep `JPXDecode` component under ISO/IEC 15444-1's irreversible 9-7 filter, and the samples
//! its Formula E-6 reconstructs, for the redaction tests that read one (ADR 7357, the owner's
//! `doc/questions/A2395`).
//!
//! No encoder this tree holds writes the 9-7 filter, so the fixture restates one: `pdf-jpx-write`'s
//! codestream (zero decomposition levels, one band, no quantisation) with COD's transformation set
//! to the 9-7 filter (ISO/IEC 15444-1 Table A.20) and QCD restated as scalar expounded quantisation
//! (ISO/IEC 15444-1 Table A.28) with the same guard bits and exponent and a mantissa of 1024. E-2
//! then decodes the same bit-planes into the same `q`, and E-3 makes the band's step
//! `2^(Rb − εb) × (1 + 1024 / 2^11)`, that is `3 × 2^(Rb − εb − 1)`, with `Rb` the depth at zero
//! levels. With no level there is no
//! wavelet and no transform, so a sample is Formula E-6 times that step plus G.1.2's shift.

/// A 9-7 codestream of one `depth`-bit component on a `width` × `height` grid, and the exponent
/// `εb` its QCD states.
pub(crate) fn codestream(depth: u8, width: u32, height: u32, samples: &[u64]) -> (Vec<u8>, u8) {
    let reversible =
        pdf_jpx_write::codestream(width, height, &[pdf_jpx_write::Plane { depth, samples }])
            .expect("the fixture's plane fits");
    restated(&reversible)
}

/// `reversible`'s main header with COD and QCD restated as the module says, every other byte as
/// written.
fn restated(reversible: &[u8]) -> (Vec<u8>, u8) {
    let mut out = reversible.get(..2).expect("SOC").to_vec();
    let mut exponent = None;
    let mut at = 2usize;
    loop {
        let marker = reversible.get(at..at + 2).expect("a main-header marker");
        if marker == [0xFF, 0x90] {
            // SOT: the tile-part, whose length counts nothing of the main header.
            out.extend_from_slice(reversible.get(at..).expect("the tile-part"));
            break;
        }
        let length = reversible
            .get(at + 2..at + 4)
            .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
            .map(|bytes| usize::from(u16::from_be_bytes(bytes)))
            .expect("a segment length");
        let segment = reversible.get(at..at + 2 + length).expect("the segment");
        match marker {
            // COD (A.6.1): the last parameter is the transformation, 1 the 5-3 filter, 0 the 9-7.
            [0xFF, 0x52] => {
                let (last, head) = segment.split_last().expect("COD's parameters");
                assert_eq!(*last, 1, "the writer states the 5-3 filter");
                out.extend_from_slice(head);
                out.push(0);
            }
            // QCD (A.6.4): `Sqcd` is the guard bits over the style, then one band's `SPqcd`.
            [0xFF, 0x5C] => {
                let (style, exponent_byte) = (
                    segment.get(4).expect("Sqcd"),
                    segment.get(5).expect("SPqcd"),
                );
                assert_eq!(style & 0x1F, 0, "the writer states no quantisation");
                let band = exponent_byte >> 3;
                let expounded = (u16::from(band) << 11) | 1024;
                out.extend_from_slice(&[0xFF, 0x5C, 0, 5, (style & 0xE0) | 2]);
                out.extend_from_slice(&expounded.to_be_bytes());
                exponent = Some(band);
            }
            _ => out.extend_from_slice(segment),
        }
        at += 2 + length;
    }
    (out, exponent.expect("a QCD segment"))
}

/// The samples Formula E-6 reconstructs from `samples` coded as [`codestream`] codes them: `r`
/// one half, the step `3 × 2^(depth − exponent − 1)`, G.1.2's shift added, rounded to the nearest
/// integer and held to the depth's range. Computed in integers over a denominator of four, so the
/// expected value carries no arithmetic of the decoder's.
pub(crate) fn reconstructed(samples: &[u64], depth: u8, exponent: u8) -> Vec<u64> {
    let mid = 1i128 << (depth - 1);
    let max = (1i128 << depth) - 1;
    samples
        .iter()
        .map(|sample| {
            let q = i128::from(*sample) - mid;
            let quadruple = q.signum() * (2 * q.abs() + 1) * 3 * (1i128 << (depth - exponent));
            let rounded = (quadruple + 4 * mid + 2).div_euclid(4);
            u64::try_from(rounded.clamp(0, max)).expect("held to the depth's range")
        })
        .collect()
}
