//! Technical Note #5177's charstrings, held one rule at a time: a glyph written to the note
//! conforms, and the same glyph with one defect departs exactly there, cited by the section that
//! states the rule.

use super::super::super::font_dict_repair::index;
use super::super::super::int5;
use super::super::super::width_tests::{
    OMITTED, cid_keyed_two_font_dicts, name_keyed_with, name_keyed_with_subroutines,
};
use super::super::Located;
use super::{Fault, Judged, Reach, judge, judge_font, judge_within};

/// The one-byte number `v` (section 3.2: a byte of 32 to 246 is `v - 139`).
const fn n(v: i8) -> u8 {
    v.cast_unsigned().wrapping_add(139)
}

const RMOVETO: u8 = 21;
const RLINETO: u8 = 5;
const ENDCHAR: u8 = 14;

/// A name-keyed program whose glyph 1 is `glyph` and glyph 0 `endchar` alone.
fn glyph(glyph: &[u8]) -> Judged {
    judge(&name_keyed_with(&[OMITTED, glyph], &[]))
}

fn faults(judged: &Judged) -> Vec<Fault> {
    judged
        .departures
        .iter()
        .map(|departure| departure.fault)
        .collect()
}

/// A name-keyed program of `glyphs` under a Private DICT whose Local Subr INDEX holds `local`.
fn with_local_subrs(glyphs: &[&[u8]], local: &[&[u8]]) -> Vec<u8> {
    // `Subrs` (19) at an offset of the Private DICT's own six bytes: the INDEX follows it, and the
    // fixture puts the Private DICT last.
    let mut private = int5(6).to_vec();
    private.push(19);
    let mut program = name_keyed_with(glyphs, &private);
    program.extend_from_slice(&index(local));
    program
}

/// A square of 50 units, drawn after `hints`, ending in `endchar`.
fn square_after(hints: &[u8]) -> Vec<u8> {
    let mut glyph = hints.to_vec();
    glyph.extend_from_slice(&[
        n(10),
        n(10),
        RMOVETO,
        n(50),
        n(0),
        n(0),
        n(50),
        RLINETO,
        ENDCHAR,
    ]);
    glyph
}

#[test]
fn glyphs_written_to_the_note_conform() {
    for (what, written) in [
        ("endchar alone (section 4.2, Note 7)", vec![ENDCHAR]),
        (
            "a width before endchar (section 3.1)",
            vec![n(100), ENDCHAR],
        ),
        ("a square", square_after(&[])),
        ("a width before the first moveto", {
            let mut g = vec![n(100)];
            g.extend(square_after(&[]));
            g
        }),
        (
            "stems declared with the hm forms, then hintmask (section 4.3)",
            square_after(&[n(0), n(10), 18, n(0), n(10), 23, 19, 0b1100_0000]),
        ),
        (
            "vstems implied by the arguments before the first mask (section 4.3)",
            square_after(&[n(0), n(10), 18, n(0), n(10), 19, 0b1000_0000]),
        ),
        (
            "arithmetic and the transient array (sections 4.4 and 4.5)",
            vec![
                n(3),
                n(4),
                12,
                10,
                n(0),
                12,
                20,
                n(0),
                12,
                21,
                12,
                18,
                ENDCHAR,
            ],
        ),
        (
            "dotsection, deprecated and accepted (Appendix C)",
            vec![12, 0, ENDCHAR],
        ),
    ] {
        let judged = glyph(&written);
        assert!(judged.conforms(), "{what}: {:?}", judged.departures);
        assert_eq!(judged.reach, Reach::Whole { glyphs: 2 });
    }
}

#[test]
fn subroutines_are_called_through_their_bias() {
    // Section 4.7: below 1 240 subroutines the bias is 107, so -107 names the first.
    let global = name_keyed_with_subroutines(&[OMITTED, &[n(-107), 29, ENDCHAR]], &[&[11]], &[]);
    let judged = judge(&global);
    assert!(judged.conforms(), "{:?}", judged.departures);
    let local = with_local_subrs(&[OMITTED, &[n(-107), 10]], &[&[ENDCHAR]]);
    let judged = judge(&local);
    assert!(judged.conforms(), "{:?}", judged.departures);
}

/// A real program: the `CFF ` table of the OpenType fixture `pdf-model`'s selection tests use,
/// written by a font tool and not by this crate.
#[test]
fn a_font_tools_charstrings_conform() {
    let otf = include_bytes!("../../../pdf-model/tests/fixtures/opentype-selection/cff.otf");
    let font = skrifa::FontRef::new(otf).expect("the fixture is an OpenType font");
    let cff = font
        .table_data(skrifa::raw::types::Tag::new(b"CFF "))
        .expect("it carries a CFF table");
    let judged = judge(cff.as_bytes());
    assert!(judged.conforms(), "{:?}", judged.departures);
}

#[test]
fn a_cid_keyed_programs_glyphs_are_run_under_their_font_dicts() {
    let judged = judge(&cid_keyed_two_font_dicts(&[], &[]));
    assert!(judged.conforms(), "{:?}", judged.departures);
    assert_eq!(judged.reach, Reach::Whole { glyphs: 4 });
}

#[test]
fn the_encoding_is_held_to_sections_3_2_and_3_3() {
    assert_eq!(faults(&glyph(&[28, 1])), [Fault::Cut]);
    assert_eq!(faults(&glyph(&[12])), [Fault::Cut]);
    assert_eq!(faults(&glyph(&[2])), [Fault::ReservedOperator(2)]);
    assert_eq!(faults(&glyph(&[12, 38])), [Fault::ReservedOperator(0x0c26)]);
    assert_eq!(
        Fault::ReservedOperator(2).citation(),
        "Technical Note #5177 section 3.3 and Appendix A"
    );
}

#[test]
fn the_limits_are_appendix_bs() {
    let mut overfull = vec![n(0); 49];
    overfull.push(ENDCHAR);
    assert_eq!(faults(&glyph(&overfull)), [Fault::StackOverflow]);
    assert_eq!(
        Fault::StackOverflow.citation(),
        "Technical Note #5177 Appendix B"
    );

    // Five `hstemhm`s of 20 stems each: the fifth passes 96.
    let mut stems = Vec::new();
    for _ in 0..5 {
        stems.extend([n(1); 40]);
        stems.push(18);
    }
    stems.push(ENDCHAR);
    assert_eq!(faults(&glyph(&stems)), [Fault::TooManyStems(100)]);

    assert_eq!(
        faults(&glyph(&[n(1), n(32), 12, 20, ENDCHAR])),
        [Fault::TransientIndex]
    );

    // Subroutine 0 calls itself, which nests past ten.
    let recursive = name_keyed_with_subroutines(&[OMITTED, &[n(-107), 29]], &[&[n(-107), 29]], &[]);
    assert_eq!(faults(&judge(&recursive)), [Fault::NestedTooDeep]);

    // 21 846 pushes and drops of three bytes each, and `endchar`: longer than 65 535 bytes.
    // The fixtures' INDEX writer states one-byte offsets, so the glyph is located by hand.
    let mut long = [n(0), 12, 18].repeat(21_846);
    long.push(ENDCHAR);
    let font = Located {
        charstrings: std::iter::once(0..long.len()).collect(),
        local_subrs: vec![None],
        font_dict_of: None,
        names: None,
        charstring_type: 2,
    };
    let mut judged = judge(&[]);
    let mut left = u64::MAX;
    assert_eq!(
        judge_font(&long, &[], &font, &mut left, &mut judged),
        Ok(())
    );
    assert_eq!(faults(&judged), [Fault::TooLong(65_539)]);
}

#[test]
fn each_operator_takes_the_arguments_section_4_gives_it() {
    let after_moveto = |body: &[u8]| {
        let mut g = vec![n(0), n(0), RMOVETO];
        g.extend_from_slice(body);
        g.push(ENDCHAR);
        faults(&glyph(&g))
    };
    assert_eq!(
        after_moveto(&[n(1), n(2), n(3), RLINETO]),
        [Fault::Arguments {
            operator: 5,
            found: 3
        }]
    );
    assert_eq!(
        after_moveto(&[n(1), n(2), n(3), n(4), n(5), 8]),
        [Fault::Arguments {
            operator: 8,
            found: 5
        }]
    );
    assert_eq!(
        after_moveto(
            &[n(1); 12]
                .iter()
                .copied()
                .chain([12, 35])
                .collect::<Vec<_>>()
        ),
        [Fault::Arguments {
            operator: 0x0c23,
            found: 12
        }]
    );
    assert_eq!(
        faults(&glyph(&[12, 10, ENDCHAR])),
        [Fault::Arguments {
            operator: 0x0c0a,
            found: 0
        }]
    );
    assert_eq!(
        faults(&glyph(&[n(1), n(2), n(-1), n(0), 12, 30, ENDCHAR])),
        [Fault::RollCount]
    );
    assert_eq!(
        Fault::Arguments {
            operator: 8,
            found: 5
        }
        .citation(),
        "Technical Note #5177 section 4.1"
    );
}

#[test]
fn the_width_is_the_first_clearing_operators_alone() {
    // Section 3.1: an extra argument at the first moveto is the width; at the second it departs.
    let g = [
        n(5),
        n(0),
        n(0),
        RMOVETO,
        n(5),
        n(0),
        n(0),
        RMOVETO,
        ENDCHAR,
    ];
    assert_eq!(
        faults(&glyph(&g)),
        [Fault::Arguments {
            operator: 21,
            found: 3
        }]
    );
}

#[test]
fn the_order_is_section_3_1s() {
    assert_eq!(
        faults(&glyph(&square_after(&[n(0), n(10), 23, n(0), n(10), 18]))),
        [Fault::HintOrder(18)]
    );
    let mut late = square_after(&[]);
    late.splice(3..3, [n(0), n(10), 1]);
    assert_eq!(faults(&glyph(&late)), [Fault::HintAfterPath(1)]);
    assert_eq!(
        faults(&glyph(&[n(0), n(0), RLINETO, ENDCHAR])),
        [Fault::PathBeforeMoveto(5)]
    );
    assert_eq!(faults(&glyph(&[n(0), n(0), RMOVETO])), [Fault::NoEndchar]);
    assert_eq!(faults(&glyph(&[ENDCHAR, n(0)])), [Fault::AfterEndchar]);
    assert_eq!(
        faults(&glyph(&[19, 0, ENDCHAR])),
        [Fault::MaskWithoutStems(19)]
    );
    assert_eq!(
        Fault::NoEndchar.citation(),
        "Technical Note #5177 sections 3.1 and 4.2"
    );
}

#[test]
fn the_masks_are_held_to_section_4_3() {
    // One stem: the mask's last seven bits are past it.
    assert_eq!(
        faults(&glyph(&square_after(&[n(0), n(10), 18, 19, 0b1100_0000]))),
        [Fault::MaskUnusedBits(19)]
    );
    assert_eq!(
        faults(&glyph(&square_after(&[n(0), n(10), 1, 19, 0b1000_0000]))),
        [Fault::StemsWithoutHintmaskForm(1)]
    );
    // Two stems' mask cut by the charstring's end.
    assert_eq!(faults(&glyph(&[n(0), n(10), 18, 19])), [Fault::Cut]);
}

#[test]
fn subroutines_are_held_to_sections_2_3_and_4_7() {
    assert_eq!(
        faults(&glyph(&[n(0), 29, ENDCHAR])),
        [Fault::SubroutineOutside {
            global: true,
            number: 107,
            count: 0
        }]
    );
    assert_eq!(
        faults(&glyph(&[n(0), 10, ENDCHAR])),
        [Fault::SubroutineOutside {
            global: false,
            number: 107,
            count: 0
        }]
    );
    let unended = name_keyed_with_subroutines(&[OMITTED, &[n(-107), 29, ENDCHAR]], &[&[n(0)]], &[]);
    assert_eq!(faults(&judge(&unended)), [Fault::SubroutineUnended]);
    assert_eq!(faults(&glyph(&[11])), [Fault::ReturnOutsideSubroutine]);
    assert_eq!(
        faults(&glyph(&[n(1), n(2), 12, 12, 29, ENDCHAR])),
        [Fault::SubroutineNumber]
    );
    assert_eq!(
        Fault::SubroutineUnended.citation(),
        "Technical Note #5177 section 2.3"
    );
}

#[test]
fn the_seac_form_is_held_to_appendix_c() {
    // The fixture's charset is ISOAdobe, so glyph n is SID n: glyph 2 is `exclam` (code 33) and
    // glyph 3 `quotedbl` (code 34). Code 0 is `.notdef` in StandardEncoding, and code 65 is `A`,
    // which these fonts do not hold.
    let seac = |bchar: i8, achar: i8| [n(0), n(0), n(bchar), n(achar), ENDCHAR];
    let built = judge(&name_keyed_with(
        &[OMITTED, &seac(33, 34), OMITTED, OMITTED],
        &[],
    ));
    assert!(built.conforms(), "{:?}", built.departures);
    assert_eq!(
        faults(&judge(&name_keyed_with(
            &[OMITTED, &seac(0, 33), OMITTED],
            &[]
        ))),
        [Fault::SeacCode(0)]
    );
    assert_eq!(
        faults(&judge(&name_keyed_with(
            &[OMITTED, &seac(65, 33), OMITTED],
            &[]
        ))),
        [Fault::SeacComponentMissing(65)]
    );
    // Glyph 2 is itself built by the seac form, and glyph 1 names it.
    assert_eq!(
        faults(&judge(&name_keyed_with(
            &[OMITTED, &seac(33, 34), &seac(34, 34), OMITTED],
            &[]
        ))),
        [Fault::SeacNested(2)]
    );
    assert_eq!(
        Fault::SeacNested(2).citation(),
        "Technical Note #5177 Appendix C"
    );
}

#[test]
fn a_program_past_the_budget_is_named_not_judged() {
    let program = name_keyed_with(&[OMITTED, &[n(0), ENDCHAR], OMITTED], &[]);
    let judged = judge_within(&program, 2);
    assert_eq!(
        judged.reach,
        Reach::PastBudget {
            judged: 1,
            glyphs: 3
        }
    );
    assert!(
        !judged.conforms(),
        "a program not judged whole does not conform"
    );
    assert_eq!(judge_within(&program, 4).reach, Reach::Whole { glyphs: 3 });
}

#[test]
fn a_layout_that_cannot_be_read_leaves_the_charstrings_unlocated() {
    assert_eq!(judge(&[1, 0, 4]).reach, Reach::NotLocated);
}
