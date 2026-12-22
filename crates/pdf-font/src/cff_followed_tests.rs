//! A program restated to follow Technical Note #5176 where the restatement changes nothing a
//! reader draws, and refused by its departure everywhere else.

use super::DictKind;
use super::conformance::{Fault, judge};
use super::int5;
use super::width_tests::{OMITTED, cid_keyed_two_font_dicts, name_keyed_with};
use super::{NotFollowed, draw, with_layout_followed};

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

/// The fault of the departure a refusal names.
fn fault(refused: NotFollowed) -> Fault {
    match refused {
        NotFollowed::Departs(departure) => departure.fault,
        NotFollowed::Unjudged => panic!("the fixtures are far inside the budget"),
    }
}

/// A header major version the note does not define (section 6) is refused by that departure,
/// alone and beside one this module restates.
#[test]
fn any_other_departure_is_refused_by_name() {
    let mut program = with_local_subr(&[]);
    program[0] = 2;
    let refused = with_layout_followed(&program).expect_err("a major version 2");
    assert_eq!(fault(refused), Fault::MajorVersion(2));

    let mut mixed = with_local_subr(&[6]);
    mixed[0] = 2;
    assert_eq!(
        fault(with_layout_followed(&mixed).expect_err("refused")),
        Fault::MajorVersion(2)
    );
}

/// Appendix A: the 16 March 2000 edition removed `ForceBoldThreshhold`, `12 15`, from Table 23, and
/// Appendix H lists the operator reserved. `.5 12 15`, as two corpus Private DICTs end, states
/// nothing a reader of that edition reads, and is dropped.
#[test]
fn the_removed_force_bold_threshold_is_dropped_and_every_glyph_draws_as_it_did() {
    // `.5` (section 4's real: 0x1e, then the nibbles `.` `5` and two ends), then `12 15`.
    let program = with_local_subr(&[0x1e, 0xa5, 0xff, 12, 15]);
    assert_eq!(
        judge(&program)
            .departures
            .into_iter()
            .map(|departure| departure.fault)
            .collect::<Vec<_>>(),
        vec![Fault::ReservedOperator(DictKind::Private, 0x0c0f)]
    );
    let restated = with_layout_followed(&program)
        .expect("restated")
        .expect("it departed");
    assert!(judge(&restated).conforms(), "{:?}", judge(&restated));
    assert_eq!(outline(&restated, 1), outline(&program, 1));
    assert!(!outline(&program, 1).0.is_empty(), "the subroutine draws");
}

/// Any other reserved operator states something the note does not say, and is refused.
#[test]
fn another_reserved_operator_is_refused_by_name() {
    let program = with_local_subr(&[139, 12, 16]);
    assert_eq!(
        fault(with_layout_followed(&program).expect_err("refused")),
        Fault::ReservedOperator(DictKind::Private, 0x0c10)
    );
}

/// `100 100 rmoveto 50 0 rlineto endchar`.
const DRAWS: &[u8] = &[239, 239, 21, 189, 139, 5, 14];

/// An INDEX of one-byte offsets (section 5).
fn index(items: &[&[u8]]) -> Vec<u8> {
    let mut out = u16::try_from(items.len())
        .expect("small")
        .to_be_bytes()
        .to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(1);
    let mut offset = 1usize;
    out.push(1);
    for item in items {
        offset = offset.checked_add(item.len()).expect("small");
        out.push(u8::try_from(offset).expect("small"));
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

/// A CID-keyed program of four glyphs, glyphs 0 and 1 drawing [`DRAWS`], under `font_dicts` Font
/// DICTs each locating an empty Private DICT, whose format 3 `FDSelect` is one range from glyph
/// `first` naming Font DICT 0.
fn cid_keyed_one_range_from(first: u8, font_dicts: usize) -> Vec<u8> {
    let header = [1u8, 0, 4, 4];
    let names = index(&[b"F"]);
    let strings = index(&[b"Adobe", b"Identity"]);
    let gsubrs = index(&[]);
    let charset = [2u8, 0, 1, 0, 2];
    let fd_select = [3u8, 0, 1, 0, first, 0, 0, 4];
    let charstrings = index(&[DRAWS, DRAWS, OMITTED, OMITTED]);
    // ROS, charset, FDSelect, CharStrings, FDArray: 17 + 6 + 7 + 6 + 7 bytes.
    let top_index_len = index(&[&[0; 43]]).len();
    let charset_at: usize = [
        header.len(),
        names.len(),
        top_index_len,
        strings.len(),
        gsubrs.len(),
    ]
    .iter()
    .sum();
    let fd_select_at: usize = [charset_at, charset.len()].iter().sum();
    let charstrings_at: usize = [fd_select_at, fd_select.len()].iter().sum();
    let fd_array_at: usize = [charstrings_at, charstrings.len()].iter().sum();
    let mut top = Vec::new();
    for operand in [391, 392, 0] {
        top.extend_from_slice(&int5(operand));
    }
    top.extend_from_slice(&[12, 30]);
    for (at, operator) in [
        (charset_at, &[15u8][..]),
        (fd_select_at, &[12, 37]),
        (charstrings_at, &[17]),
        (fd_array_at, &[12, 36]),
    ] {
        top.extend_from_slice(&int5(i64::try_from(at).expect("small")));
        top.extend_from_slice(operator);
    }
    // An empty Private DICT at the program's end (section 15 allows one of no bytes).
    let font_dict = |private_at: usize| {
        let mut dict = int5(0).to_vec();
        dict.extend_from_slice(&int5(i64::try_from(private_at).expect("small")));
        dict.push(18);
        dict
    };
    let fd_array_len = index(&vec![&font_dict(0)[..]; font_dicts]).len();
    let fd = font_dict([fd_array_at, fd_array_len].iter().sum());
    let mut out = header.to_vec();
    for part in [
        &names[..],
        &index(&[&top]),
        &strings,
        &gsubrs,
        &charset,
        &fd_select,
        &charstrings,
        &index(&vec![&fd[..]; font_dicts]),
    ] {
        out.extend_from_slice(part);
    }
    out
}

/// Section 19: the first range must have a `first` of 0, and an FD index accesses one of the Font
/// DICTs the Font DICT INDEX holds. Under one, the glyphs before the range can be given only the
/// index the range states, and the range is written from glyph 0.
#[test]
fn a_first_range_past_glyph_zero_under_one_font_dict_is_written_from_it() {
    let program = cid_keyed_one_range_from(1, 1);
    assert_eq!(
        judge(&program)
            .departures
            .into_iter()
            .map(|departure| departure.fault)
            .collect::<Vec<_>>(),
        vec![Fault::FirstRangeNotGlyphZero]
    );
    let restated = with_layout_followed(&program)
        .expect("restated")
        .expect("it departed");
    assert!(judge(&restated).conforms(), "{:?}", judge(&restated));
    assert_eq!(restated.len(), program.len(), "written in place");
    for glyph in 0..2 {
        assert_eq!(outline(&restated, glyph), outline(&program, glyph));
    }
    assert_eq!(
        with_layout_followed(&cid_keyed_one_range_from(0, 1)),
        Ok(None)
    );
}

/// Under two Font DICTs, which one the glyphs before the first range meant is not in the file.
#[test]
fn a_first_range_past_glyph_zero_under_two_font_dicts_is_refused_by_name() {
    let program = cid_keyed_one_range_from(1, 2);
    assert_eq!(
        fault(with_layout_followed(&program).expect_err("refused")),
        Fault::FirstRangeNotGlyphZero
    );
}
