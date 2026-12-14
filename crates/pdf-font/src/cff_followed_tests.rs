//! A program restated to follow Technical Note #5176 where the restatement changes nothing a
//! reader draws, and refused by its departure everywhere else.

use super::DictKind;
use super::conformance::{Fault, judge};
use super::int5;
use super::width_tests::{OMITTED, cid_keyed_two_font_dicts, name_keyed_with};
use super::{draw, with_layout_followed};

/// The segments a pen is given, each point by its bits, so two outlines compare exactly.
#[derive(Default, Debug, PartialEq)]
struct Segments(Vec<(u8, [u32; 2])>);

impl skrifa::outline::OutlinePen for Segments {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((0, [x.to_bits(), y.to_bits()]));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((1, [x.to_bits(), y.to_bits()]));
    }
    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.0.push((2, [x.to_bits(), y.to_bits()]));
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.0.push((3, [x.to_bits(), y.to_bits()]));
    }
    fn close(&mut self) {
        self.0.push((4, [0; 2]));
    }
}

fn outline(program: &[u8], glyph: u16) -> Segments {
    let mut pen = Segments::default();
    draw(program, glyph, &mut pen).expect("the glyph draws");
    pen
}

/// `-107 callsubr endchar`: local subroutine 0, the bias below 1240 subroutines being 107
/// (Technical Note #5177, section 4.7).
const CALLS_SUBR_0: &[u8] = &[32, 10, 14];

/// `100 100 rmoveto 50 0 rlineto return`.
const SUBR_0: &[u8] = &[239, 239, 21, 189, 139, 5, 11];

/// A name-keyed program whose Private DICT holds `entries` and then `Subrs`, the Local Subr INDEX
/// holding [`SUBR_0`] directly after the DICT, and whose glyph 1 calls it.
fn with_local_subr(entries: &[u8]) -> Vec<u8> {
    let mut private = entries.to_vec();
    private.extend_from_slice(&int5(
        i64::try_from(entries.len().checked_add(6).expect("small")).expect("small"),
    ));
    private.push(19);
    let mut program = name_keyed_with(&[OMITTED, CALLS_SUBR_0], &private);
    // A Local Subr INDEX of one item, one-byte offsets.
    program.extend_from_slice(&[
        0,
        1,
        1,
        1,
        u8::try_from(SUBR_0.len().checked_add(1).expect("small")).expect("small"),
    ]);
    program.extend_from_slice(SUBR_0);
    program
}

/// ISO 32000-2 §9.9's Table 124 holds a `Type1C` program to Technical Note #5176; Table 6 makes a
/// delta operand one or more numbers, and Table 23 gives `BlueValues`, `OtherBlues`,
/// `FamilyBlues`, `FamilyOtherBlues`, `StemSnapH` and `StemSnapV` no default, so the empty array
/// and the absent entry state the same thing and the entry is dropped.
#[test]
fn an_empty_delta_array_is_dropped_and_every_glyph_draws_as_it_did() {
    let empty_arrays = [6, 7, 8, 9, 12, 12, 12, 13];
    let program = with_local_subr(&empty_arrays);
    let before: Vec<Fault> = judge(&program)
        .departures
        .into_iter()
        .map(|departure| departure.fault)
        .collect();
    assert_eq!(before.len(), 6, "{before:?}");
    let restated = with_layout_followed(&program)
        .expect("restated")
        .expect("it departed");
    assert!(judge(&restated).conforms(), "{:?}", judge(&restated));
    assert_eq!(outline(&restated, 1), outline(&program, 1));
    assert!(!outline(&program, 1).0.is_empty(), "the subroutine draws");
}

#[test]
fn a_program_that_follows_the_layout_is_left_alone() {
    let program = with_local_subr(&[]);
    assert_eq!(with_layout_followed(&program), Ok(None));
}

/// Section 15 requires a Private DICT and allows one of no bytes; section 18 asks one of every
/// Font DICT. Given an empty one, a Font DICT keeps its own entries.
#[test]
fn a_font_dict_with_no_private_dict_is_given_an_empty_one() {
    let mut program = cid_keyed_two_font_dicts(&[], &[]);
    // FD 0's `0 <at> Private` becomes `0 <at> XUID`: a Font DICT locating no Private DICT.
    let fd_0 = program
        .windows(6)
        .position(|window| window[..5] == int5(0) && window[5] == 29)
        .expect("FD 0's size operand");
    program[fd_0 + 10] = 14;
    assert!(
        judge(&program)
            .departures
            .iter()
            .any(|departure| departure.fault == Fault::Missing(DictKind::Font, 18)),
        "{:?}",
        judge(&program)
    );
    let restated = with_layout_followed(&program)
        .expect("restated")
        .expect("it departed");
    assert!(judge(&restated).conforms(), "{:?}", judge(&restated));
    assert_eq!(outline(&restated, 3), outline(&program, 3));
}

/// Section 19 selects no Font DICT for a glyph before format 3's first range: which one the
/// producer meant is not in the file, so the program is refused by that departure.
#[test]
fn any_other_departure_is_refused_by_name() {
    let mut program = with_local_subr(&[]);
    program[0] = 2;
    let refused = with_layout_followed(&program).expect_err("a major version 2");
    assert_eq!(refused.departure.fault, Fault::MajorVersion(2));

    let mut mixed = with_local_subr(&[6]);
    mixed[0] = 2;
    assert_eq!(
        with_layout_followed(&mixed)
            .expect_err("refused")
            .departure
            .fault,
        Fault::MajorVersion(2)
    );
}
