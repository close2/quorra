//! A program's charstrings restated to follow Technical Note #5177 where the restatement changes
//! nothing a reader draws, and refused by their departure everywhere else (ADR 7726).

use super::conformance::charstrings::{Fault, judge};
use super::width_tests::{OMITTED, name_keyed_with};
use super::{
    CharstringsNotFollowed, Layout, OP_CHARSTRINGS, dict_int, index_items,
    with_charstrings_followed,
};

/// Glyph `glyph`'s charstring as `program` holds it.
fn charstring(program: &[u8], glyph: usize) -> Vec<u8> {
    let layout = Layout::read(program).expect("a layout");
    let at = layout
        .entries
        .iter()
        .find(|(_, op)| *op == OP_CHARSTRINGS)
        .and_then(|(operands, _)| dict_int(operands))
        .and_then(|at| usize::try_from(at).ok())
        .expect("a CharStrings offset");
    index_items(program, at)
        .expect("a CharStrings INDEX")
        .get(glyph)
        .expect("the glyph")
        .to_vec()
}

/// The program with glyph 1 as `glyph`, after `.notdef`'s bare `endchar`.
fn with_glyph(glyph: &[u8]) -> Vec<u8> {
    name_keyed_with(&[OMITTED, glyph], &[])
}

/// The restatement of a program with glyph 1 as `glyph`, which the judge then finds conforming.
fn restated(glyph: &[u8]) -> Vec<u8> {
    let source = with_glyph(glyph);
    assert!(!judge(&source).departures.is_empty(), "the source departs");
    let restated = with_charstrings_followed(&source)
        .expect("restated")
        .expect("something to restate");
    assert!(judge(&restated).conforms(), "{:?}", judge(&restated));
    restated
}

#[test]
fn a_conforming_program_is_left_as_it_is() {
    // `100 100 rmoveto 50 hlineto endchar`
    let source = with_glyph(&[239, 239, 21, 189, 6, 14]);
    assert_eq!(with_charstrings_followed(&source), Ok(None));
}

#[test]
fn a_line_operator_with_no_argument_is_removed() {
    // `100 100 rmoveto 50 hlineto hlineto endchar` (section 4.1: no argument, no segment).
    let program = restated(&[239, 239, 21, 189, 6, 6, 14]);
    assert_eq!(charstring(&program, 1), [239, 239, 21, 189, 6, 14]);
}

#[test]
fn a_curve_operator_with_no_argument_is_removed() {
    // `100 100 rmoveto hvcurveto 50 hlineto endchar`
    let program = restated(&[239, 239, 21, 31, 189, 6, 14]);
    assert_eq!(charstring(&program, 1), [239, 239, 21, 189, 6, 14]);
}

#[test]
fn bytes_after_endchar_are_removed() {
    // `.notdef`-like `endchar endchar` (sections 3.1 and 4.2).
    let program = restated(&[14, 14]);
    assert_eq!(charstring(&program, 1), [14]);
}

#[test]
fn a_mask_over_no_stem_is_removed_and_the_width_kept() {
    // `71 cntrmask 62 280 rmoveto endchar`: 71 is the width (section 3.1), the mask over no stem
    // is no bytes long (section 4.3).
    let program = restated(&[210, 20, 201, 247, 172, 21, 14]);
    assert_eq!(charstring(&program, 1), [210, 201, 247, 172, 21, 14]);
}

#[test]
fn stems_out_of_order_are_written_horizontal_first() {
    // `10 20 vstem 30 40 hstem 100 100 rmoveto endchar`
    let program = restated(&[149, 159, 3, 169, 179, 1, 239, 239, 21, 14]);
    assert_eq!(
        charstring(&program, 1),
        [169, 179, 1, 149, 159, 3, 239, 239, 21, 14]
    );
}

#[test]
fn the_width_stays_first_when_stems_are_reordered() {
    // `5 10 20 vstem 30 40 hstem 100 100 rmoveto endchar`: 5 is the width.
    let program = restated(&[144, 149, 159, 3, 169, 179, 1, 239, 239, 21, 14]);
    assert_eq!(
        charstring(&program, 1),
        [144, 169, 179, 1, 149, 159, 3, 239, 239, 21, 14]
    );
}

#[test]
fn stems_out_of_order_under_a_mask_are_refused() {
    // `10 20 vstemhm 30 40 hstemhm hintmask 0xc0 100 100 rmoveto endchar`: the mask numbers the
    // stems by their order (section 4.3), so they are not reordered.
    let source = with_glyph(&[149, 159, 23, 169, 179, 18, 19, 0xc0, 239, 239, 21, 14]);
    assert!(matches!(
        with_charstrings_followed(&source),
        Err(CharstringsNotFollowed::Runs(departure))
            if matches!(departure.fault, Fault::HintOrder(18))
    ));
}

#[test]
fn a_call_into_a_subroutine_the_program_lacks_is_refused() {
    // `0 callgsubr endchar` with an empty Global Subr INDEX (section 4.7).
    let source = with_glyph(&[139, 29, 14]);
    assert!(matches!(
        with_charstrings_followed(&source),
        Err(CharstringsNotFollowed::Runs(departure))
            if matches!(departure.fault, Fault::SubroutineOutside { global: true, .. })
    ));
}

#[test]
fn a_moveto_with_no_argument_is_refused() {
    // `rmoveto 50 hlineto endchar`: a moveto begins a contour, so it is not dropped.
    let source = with_glyph(&[21, 189, 6, 14]);
    assert!(matches!(
        with_charstrings_followed(&source),
        Err(CharstringsNotFollowed::Runs(departure))
            if matches!(departure.fault, Fault::Arguments { operator: 21, found: 0 })
    ));
}
