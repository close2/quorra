//! Every processing-element shape a version 4 lookup table may state, the encoding a `lut16Type`
//! table's connection side is read in, a grey profile under a Lab connection space, and the
//! order an intent's missing table falls back in (review 2344, I01 to I05).
//!
//! Each expected value is the ICC's own arithmetic, done by hand on a profile built here byte by
//! byte, and the comment above each test names the clause that arithmetic is from. The ICC texts
//! on this disk are read under a single-reader licence, so they are cited and not quoted.

use super::fixtures::{
    Stages, black_only_clut, gamma_curve, mft2_tag, profile_of, v4_lut_tag, xyz_tag,
};
use super::{A2b, Profile, Rendering};

/// What one unit of a table's normalised output is in PCSXYZ: ICC.1:2022 clause 6.3.4.3 puts
/// 1.0 at `0x8000`, so the full `0xFFFF` is `65535 / 32768` of it.
const XYZ_UNIT: f32 = 65535.0 / 32768.0;

/// The D50 white the connection space is relative to (ICC.1:2022 clause 7.2.16).
const D50: [f32; 3] = [0.9642, 1.0, 0.8249];

fn no_compensation() -> Rendering {
    Rendering::new(A2b::Colorimetric, false)
}

fn assert_close(got: [f32; 3], want: [f32; 3], what: &str) {
    for (axis, (got, want)) in got.iter().zip(want).enumerate() {
        assert!(
            (got - want).abs() < 1e-3,
            "{what}: axis {axis} is {got} where the clause's arithmetic gives {want}"
        );
    }
}

/// A version 4 RGB profile over PCSXYZ whose `A2B1` is `tag`.
fn rgb_profile(tag: Vec<u8>) -> Profile {
    Profile::parse(&profile_of(*b"RGB ", *b"XYZ ", 4, &[(*b"A2B1", tag)]))
        .expect("the assembled profile parses")
}

/// ICC.1:2022 clause 10.12.1's first permitted combination: "B" curves alone, input and output
/// counts equal, every other offset zero, which the clause reads as an element not present and
/// an operation not performed. So the table is the B curves and nothing else: gammas of 2, 1
/// and 1 take a grey of 0.5 to 0.25, 0.5 and 0.5, which PCSXYZ decodes by [`XYZ_UNIT`].
#[test]
fn a_to_cie_table_of_b_curves_alone_is_its_b_curves() {
    let profile = rgb_profile(v4_lut_tag(
        *b"mAB ",
        3,
        3,
        &Stages {
            b: Some(&[2.0, 1.0, 1.0]),
            ..Stages::default()
        },
    ));
    let xyz = profile.to_xyz_with(&[0.5, 0.5, 0.5], no_compensation());
    assert_close(
        xyz,
        [0.25 * XYZ_UNIT, 0.5 * XYZ_UNIT, 0.5 * XYZ_UNIT],
        "B curves alone",
    );
}

/// Clause 10.12.1's second combination, M curves, the matrix and B curves, in that order.
/// Clause 10.12.5's Equation (17) is `Y1 = e1 X1 + e2 X2 + e3 X3 + e10` and its two siblings,
/// clipped to 0 to 1. M gammas of 2 take 0.6 to 0.36; half of that plus offsets of 0.1, 0.2 and
/// 0 is 0.28, 0.38 and 0.18; identity B curves leave them there.
#[test]
fn a_to_cie_table_of_m_curves_a_matrix_and_b_curves_runs_all_three() {
    let profile = rgb_profile(v4_lut_tag(
        *b"mAB ",
        3,
        3,
        &Stages {
            b: Some(&[1.0, 1.0, 1.0]),
            matrix: Some([0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 0.1, 0.2, 0.0]),
            m: Some(&[2.0, 2.0, 2.0]),
            ..Stages::default()
        },
    ));
    let xyz = profile.to_xyz_with(&[0.6, 0.6, 0.6], no_compensation());
    assert_close(
        xyz,
        [0.28 * XYZ_UNIT, 0.38 * XYZ_UNIT, 0.18 * XYZ_UNIT],
        "M, matrix, B",
    );
}

/// Clause 10.12.1's fourth combination, all five elements: A curves, CLUT, M curves, matrix,
/// B curves. A grey profile's one input reaches three outputs through a two-point CLUT that is
/// the identity ramp on each; M gammas of 1, 2 and 1 then make 0.5 into 0.5, 0.25 and 0.5; a
/// matrix whose first two rows are swapped, with an offset of 0.1 on the third, gives 0.25, 0.5
/// and 0.6. Running the matrix before the M curves would give 0.5, 0.25 and 0.6 instead.
#[test]
fn a_to_cie_table_of_all_five_elements_runs_them_in_the_clauses_order() {
    let tag = v4_lut_tag(
        *b"mAB ",
        1,
        3,
        &Stages {
            b: Some(&[1.0, 1.0, 1.0]),
            matrix: Some([0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.1]),
            m: Some(&[1.0, 2.0, 1.0]),
            clut: Some(&[0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF]),
            a: Some(&[1.0]),
        },
    );
    let profile = Profile::parse(&profile_of(*b"GRAY", *b"XYZ ", 4, &[(*b"A2B1", tag)]))
        .expect("the assembled profile parses");
    let xyz = profile.to_xyz_with(&[0.5], no_compensation());
    assert_close(
        xyz,
        [0.25 * XYZ_UNIT, 0.5 * XYZ_UNIT, 0.6 * XYZ_UNIT],
        "A, CLUT, M, matrix, B",
    );
}

/// A version 4 RGB profile whose two directions are the tags given: `A2B1` B curves of gamma
/// one, and `b2a` as its `B2A1`.
fn two_way_rgb_profile(b2a: Vec<u8>) -> Profile {
    let a2b = v4_lut_tag(
        *b"mAB ",
        3,
        3,
        &Stages {
            b: Some(&[1.0, 1.0, 1.0]),
            ..Stages::default()
        },
    );
    Profile::parse(&profile_of(
        *b"RGB ",
        *b"XYZ ",
        4,
        &[(*b"A2B1", a2b), (*b"B2A1", b2a)],
    ))
    .expect("the assembled profile parses")
}

/// The PCSXYZ colour clause 6.3.4.3 encodes as `value` on every axis of a table's input.
fn xyz_encoded_as(value: f32) -> [f32; 3] {
    [value * XYZ_UNIT; 3]
}

/// Clause 10.13.1's first and second permitted combinations of `lutBToAType`, "B" alone and
/// B, matrix, M, carry no CLUT, and the profile carrying one is bidirectional (ISO 32000-2
/// §11.3.4). B gammas of 2, 1, 1 take an input encoded as 0.5 to 0.25, 0.5, 0.5. With identity
/// B curves, a matrix of half plus 0.1, and M gammas of 2, 0.5 becomes 0.35 and then 0.1225.
#[test]
fn a_from_cie_table_without_a_clut_is_evaluated() {
    let alone = two_way_rgb_profile(v4_lut_tag(
        *b"mBA ",
        3,
        3,
        &Stages {
            b: Some(&[2.0, 1.0, 1.0]),
            ..Stages::default()
        },
    ));
    assert!(
        alone.is_bidirectional(),
        "B curves alone are a from-CIE table"
    );
    let device = alone
        .to_device(xyz_encoded_as(0.5), no_compensation())
        .expect("a from-CIE table");
    assert_close(
        [device[0], device[1], device[2]],
        [0.25, 0.5, 0.5],
        "B curves alone",
    );

    let shaped = two_way_rgb_profile(v4_lut_tag(
        *b"mBA ",
        3,
        3,
        &Stages {
            b: Some(&[1.0, 1.0, 1.0]),
            matrix: Some([0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 0.1, 0.1, 0.1]),
            m: Some(&[2.0, 2.0, 2.0]),
            ..Stages::default()
        },
    ));
    let device = shaped
        .to_device(xyz_encoded_as(0.5), no_compensation())
        .expect("a from-CIE table");
    assert_close(
        [device[0], device[1], device[2]],
        [0.1225, 0.1225, 0.1225],
        "B, matrix, M",
    );
}

/// A table whose element counts no arithmetic can join is still refused: clause 10.12.3 says
/// the CLUT shall be present where input and output counts differ, so a one-to-three table
/// without one states no colour.
#[test]
fn a_to_cie_table_whose_elements_cannot_join_is_refused() {
    let no_clut = v4_lut_tag(
        *b"mAB ",
        1,
        3,
        &Stages {
            b: Some(&[1.0, 1.0, 1.0]),
            ..Stages::default()
        },
    );
    assert!(
        Profile::parse(&profile_of(*b"GRAY", *b"XYZ ", 4, &[(*b"A2B1", no_clut)])).is_none(),
        "one input cannot become three outputs without a table"
    );
}

/// ICC.1:2022 clause 10.10: on its PCS side a `lut16Type` table encodes PCSLAB in the legacy
/// sixteen-bit form of Tables 42 and 43 whatever the profile's version, and clause 6.3.4.2's
/// NOTE 3 names it one of the only two tag types that do. So a version 4 profile's `mft2` entry
/// of `0xFF00` is L\* 100 and `0x8000` is a\* and b\* 0, which is the D50 white itself. Read
/// with the version 4 encoding they would be L\* 99.61 and a\* = b\* = -0.498.
#[test]
fn a_lut16_table_in_a_version_4_profile_reads_the_legacy_lab_encoding() {
    for version in [2, 4] {
        let clut = [0, 0x8000, 0x8000, 0xFF00, 0x8000, 0x8000];
        let profile = Profile::parse(&profile_of(
            *b"GRAY",
            *b"Lab ",
            version,
            &[(*b"A2B1", mft2_tag(1, 3, &clut))],
        ))
        .expect("the assembled profile parses");
        let xyz = profile.to_xyz_with(&[1.0], no_compensation());
        assert_close(
            xyz,
            D50,
            &format!("lut16 white in a version {version} profile"),
        );
    }
}

/// The same clause from the other side: a version 4 profile's `mft2` "from CIE" table reads its
/// PCSLAB input in the legacy encoding, L\* 50 at `0.5 × 65280 / 65535` and a\* = b\* = 0 at
/// `128 / 255` of the same scale. The table's rule is one minus each input on the first three
/// inks.
#[test]
fn a_lut16_from_cie_table_in_a_version_4_profile_reads_the_legacy_lab_encoding() {
    let profile = Profile::parse(&profile_of(
        *b"CMYK",
        *b"Lab ",
        4,
        &[
            (*b"A2B1", mft2_tag(4, 3, &[0x8000u16; 48])),
            (
                *b"B2A1",
                mft2_tag(3, 4, &super::fixtures::complement_clut()),
            ),
        ],
    ))
    .expect("parses");
    let inks = profile
        .to_device(crate::colour::lab_to_xyz(50.0, 0.0, 0.0), no_compensation())
        .expect("a from-CIE table");
    let scale = 65280.0 / 65535.0;
    let want = [
        1.0 - 0.5 * scale,
        1.0 - 128.0 / 255.0 * scale,
        1.0 - 128.0 / 255.0 * scale,
    ];
    assert_close(
        [inks[0], inks[1], inks[2]],
        want,
        "legacy Lab into a lut16 table",
    );
}

/// ICC.1:2022 Annex F.2: the grey TRC's output is the PCS's achromatic channel from 0 to 1,
/// multiplied by the PCS white's value in the encoding the header names. Under PCSLAB that is
/// L\* = 100 × TRC with a\* = b\* = 0, so an identity curve at 0.5 is L\* 50, whose relative
/// luminance is `((50 + 16) / 116)³ = 0.1842` (CIE 15's inverse, ICC.1:2022 Annex A) — not the
/// 0.5 a PCSXYZ reading of the same curve gives.
#[test]
fn a_grey_curve_under_a_lab_connection_space_is_lightness() {
    for (pcs, luminance) in [
        (*b"Lab ", ((50.0f32 + 16.0) / 116.0).powi(3)),
        (*b"XYZ ", 0.5),
    ] {
        let profile = Profile::parse(&profile_of(
            *b"GRAY",
            pcs,
            4,
            &[(*b"kTRC", gamma_curve(1.0))],
        ))
        .expect("the assembled profile parses");
        let xyz = profile.to_xyz_with(&[0.5], no_compensation());
        assert_close(
            xyz,
            D50.map(|white| white * luminance),
            &format!("a grey TRC of 0.5 under {}", String::from_utf8_lossy(&pcs)),
        );
    }
}

/// ICC.1:2022 clause 8.10.2: for an intent whose own tag is absent, step c is `AToB0Tag` (or
/// `BToA0Tag`), before the TRCs and colourants of step d. So a profile stating `A2B0` and
/// `A2B1` but no `A2B2` answers Saturation with `A2B0`, not `A2B1`. The tables are constants:
/// `0x2000` is an XYZ of 0.25 on every axis (clause 6.3.4.3), `0x4000` one of 0.5.
#[test]
fn a_missing_intent_table_falls_back_to_the_perceptual_one() {
    let constant = |code: u16| vec![code; 16 * 3];
    let profile = Profile::parse(&profile_of(
        *b"CMYK",
        *b"XYZ ",
        2,
        &[
            (*b"A2B0", mft2_tag(4, 3, &constant(0x2000))),
            (*b"A2B1", mft2_tag(4, 3, &constant(0x4000))),
        ],
    ))
    .expect("parses");
    let cmyk = [0.3, 0.3, 0.3, 0.3];
    assert_close(
        profile.to_xyz_with(&cmyk, Rendering::new(A2b::Saturation, false)),
        [0.25; 3],
        "Saturation without A2B2 is A2B0",
    );
    assert_close(
        profile.to_xyz_with(&cmyk, Rendering::new(A2b::Colorimetric, false)),
        [0.5; 3],
        "RelativeColorimetric is A2B1",
    );
}

/// Clause 8.10.2's step c in the other direction: Saturation with no `B2A2` enters by `B2A0`.
/// Each table puts a fifth (`0x3333`) on one ink only — cyan for `B2A0`, magenta for `B2A1`.
#[test]
fn a_missing_intent_from_cie_table_falls_back_to_the_perceptual_one() {
    let constant = |ink: usize| {
        let mut clut = Vec::with_capacity(32);
        for _ in 0..8 {
            for axis in 0..4usize {
                clut.push(if axis == ink { 0x3333 } else { 0 });
            }
        }
        clut
    };
    let profile = Profile::parse(&profile_of(
        *b"CMYK",
        *b"XYZ ",
        2,
        &[
            (*b"A2B1", mft2_tag(4, 3, &black_only_clut())),
            (*b"B2A0", mft2_tag(3, 4, &constant(0))),
            (*b"B2A1", mft2_tag(3, 4, &constant(1))),
        ],
    ))
    .expect("parses");
    let device = profile
        .to_device([0.4; 3], Rendering::new(A2b::Saturation, false))
        .expect("a from-CIE table");
    assert!(
        (device[0] - 0.2).abs() < 1e-3 && device[1].abs() < 1e-3,
        "Saturation without B2A2 is B2A0's cyan: {device:?}"
    );
}

/// ISO 32000-2 §8.6.5.5 has a processor substitute the alternate for a profile of a later ICC
/// version it cannot properly process, and ICC.2:2023 clause 7.2.18 lets a version 5 profile's
/// PCS illuminant (header bytes 68 to 79) be other than D50, against which every table here is
/// read. So a version 5 profile stating D65 is refused, and one stating D50 is read; a version 4
/// profile's field is D50 by ICC.1:2022 clause 7.2.16 and is not consulted.
#[test]
fn a_later_version_profile_against_another_illuminant_is_not_read() {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values they encode"
    )]
    let with_illuminant = |version: u8, illuminant: [f32; 3]| {
        let mut bytes = profile_of(*b"GRAY", *b"XYZ ", version, &[(*b"kTRC", gamma_curve(1.0))]);
        for (index, value) in illuminant.into_iter().enumerate() {
            let at = 68 + 4 * index;
            bytes[at..at + 4].copy_from_slice(&((value * 65536.0).round() as i32).to_be_bytes());
        }
        bytes
    };
    let d65 = [0.9505, 1.0, 1.089];
    assert!(
        Profile::parse(&with_illuminant(5, d65)).is_none(),
        "version 5 under D65"
    );
    assert!(
        Profile::parse(&with_illuminant(5, D50)).is_some(),
        "version 5 under D50"
    );
    assert!(
        Profile::parse(&with_illuminant(4, [0.0; 3])).is_some(),
        "version 4's field"
    );
}

/// Clauses 10.10 to 10.13 give a table one input channel per component of the data colour space and
/// one output per component of the connection space (Table 41). An `A2B1` of an RGB profile that
/// takes four, or two, or that gives two or four, states no transform of an RGB colour, and the
/// profile is refused so that ISO 32000-2 Table 65's `/Alternate` answers (review 2344's I06).
#[test]
fn a_to_cie_table_of_other_counts_than_the_header_is_no_transform() {
    let parsed = |inputs: usize, outputs: usize| {
        let clut = vec![0x4000u16; (1 << inputs) * outputs];
        Profile::parse(&profile_of(
            *b"RGB ",
            *b"XYZ ",
            2,
            &[(*b"A2B1", mft2_tag(inputs, outputs, &clut))],
        ))
    };
    assert!(parsed(3, 3).is_some(), "the counts the header states");
    for (inputs, outputs) in [(4, 3), (2, 3), (3, 2), (3, 4)] {
        assert!(
            parsed(inputs, outputs).is_none(),
            "{inputs} in and {outputs} out"
        );
    }
}

/// An RGB profile of colourants alone whose tone curves are clause 10.18's type 2, `(aX + b)^g + c`
/// with a gamma of 2.2 and a constant of 0.05, so that its darkest colour is a twentieth of white
/// and not zero. `white` is its media white point, as an output profile states it.
fn lifted_matrix_profile(white: [f32; 3]) -> Profile {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fixture's constants are written as the fixed-point values it encodes"
    )]
    let curve = || {
        let mut tag = b"para\0\0\0\0\0\x02\0\0".to_vec();
        for value in [2.2f32, 0.95, 0.0, 0.05] {
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag
    };
    Profile::parse(&profile_of(
        *b"RGB ",
        *b"XYZ ",
        2,
        &[
            (*b"wtpt", xyz_tag(white)),
            (*b"rXYZ", xyz_tag([0.4361, 0.2225, 0.0139])),
            (*b"gXYZ", xyz_tag([0.3851, 0.7169, 0.0971])),
            (*b"bXYZ", xyz_tag([0.1431, 0.0606, 0.7139])),
            (*b"rTRC", curve()),
            (*b"gTRC", curve()),
            (*b"bTRC", curve()),
        ],
    ))
    .expect("the assembled profile parses")
}

/// ISO 32000-2 §11.3.4 asks a blending space's profile for both directions, and a colour taken out
/// and brought back is the colour it was, whichever of §8.6.5.9's compensation and §8.6.5.8's
/// absolute intent the way out applied. A matrix profile's way back undid neither once: the
/// compensation not at all (review 2344's I09), and the media white twice.
#[test]
fn a_matrix_profile_brings_back_the_colour_it_gave_under_every_rendering() {
    let profile = lifted_matrix_profile([0.8, 0.85, 0.6]);
    let compensating = profile.to_xyz_with(&[0.0; 3], Rendering::compensating());
    assert!(
        compensating.iter().all(|value| value.abs() < 1e-3),
        "the fixture's black is compensated: {compensating:?}"
    );
    for rendering in [
        no_compensation(),
        Rendering::compensating(),
        Rendering::new(A2b::Absolute, false),
    ] {
        for stated in [[0.5f32, 0.5, 0.5], [0.9, 0.4, 0.2], [0.3, 0.6, 1.0]] {
            let back = profile
                .to_device(profile.to_xyz_with(&stated, rendering), rendering)
                .expect("a matrix profile converts both ways");
            assert_close(
                [back[0], back[1], back[2]],
                stated,
                &format!("{rendering:?}"),
            );
        }
    }
}
