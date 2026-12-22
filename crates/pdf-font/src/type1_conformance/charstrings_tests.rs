//! The Adobe Type 1 Font Format's charstrings, held one rule at a time: the book's own examples
//! conform, and the same glyph with one defect departs exactly there, cited by the section and
//! page that state the rule.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "fixture builders over charstrings of a few dozen bytes: every quantity is small, and \
              a wrong value is what the assertions exist to catch"
)]

use super::super::tests::{Parts, conforming, encrypt, glyph, subr};
use super::{CHARSTRING_KEY, CounterOrder, Fault, FlexShape, Judged, Reach, judge, judge_within};

const HSTEM: u8 = 1;
const VSTEM: u8 = 3;
const RLINETO: u8 = 5;
const HLINETO: u8 = 6;
const VLINETO: u8 = 7;
const CLOSEPATH: u8 = 9;
const CALLSUBR: u8 = 10;
const RETURN: u8 = 11;
const HSBW: u8 = 13;
const ENDCHAR: u8 = 14;
const RMOVETO: u8 = 21;
const HMOVETO: u8 = 22;
const ESCAPE: u8 = 12;

/// `value` in section 6.2's number encoding (page 48).
fn num(value: i32) -> Vec<u8> {
    match value {
        -107..=107 => vec![u8::try_from(value + 139).expect("one byte")],
        108..=1131 => {
            let v = value - 108;
            vec![
                u8::try_from(v / 256 + 247).expect("one byte"),
                u8::try_from(v % 256).expect("one byte"),
            ]
        }
        -1131..=-108 => {
            let v = -value - 108;
            vec![
                u8::try_from(v / 256 + 251).expect("one byte"),
                u8::try_from(v % 256).expect("one byte"),
            ]
        }
        _ => [&[255_u8][..], &value.to_be_bytes()].concat(),
    }
}

/// Numbers then a command, as a charstring states them.
fn op(numbers: &[i32], command: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = numbers.iter().flat_map(|n| num(*n)).collect();
    out.extend_from_slice(command);
    out
}

/// A charstring encrypted as section 7.3 asks, behind four random bytes.
fn encrypted(plain: &[u8]) -> Vec<u8> {
    encrypt(
        &[[0x11, 0x22, 0x33, 0x44].as_slice(), plain].concat(),
        CHARSTRING_KEY,
    )
}

/// The book's `C` of section 6.6 (page 59), as its hexadecimal form gives it.
const BOOK_C: &str = "BDF9B40D8BEF038BEF01F8ECEF018B16F95006EF07FCEC06F88807F8EC06EF07FD5006090E";

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hexadecimal"))
        .collect()
}

/// `0 500 hsbw endchar`: a `.notdef` of no marks.
fn notdef() -> Vec<u8> {
    [op(&[0, 500], &[HSBW]), vec![ENDCHAR]].concat()
}

/// Section 8.4's four first `Subrs` entries (page 78).
fn first_four() -> Vec<Vec<u8>> {
    vec![
        op(
            &[3, 0],
            &[ESCAPE, 16, ESCAPE, 17, ESCAPE, 17, ESCAPE, 33, RETURN],
        ),
        op(&[0, 1], &[ESCAPE, 16, RETURN]),
        op(&[0, 2], &[ESCAPE, 16, RETURN]),
        vec![RETURN],
    ]
}

/// A program of `glyphs` (each plain, `.notdef` first added) and `subrs` (plain), with `private`
/// added to the Private dictionary.
fn program(glyphs: &[(&str, Vec<u8>)], subrs: &[Vec<u8>], private: &str) -> Parts {
    let mut parts = conforming();
    parts.private.extend_from_slice(private.as_bytes());
    let mut subrs_text = format!("/Subrs {} array\n", subrs.len().max(1)).into_bytes();
    for (index, plain) in (0_i64..).zip(subrs) {
        subrs_text.extend(subr(index, &encrypted(plain)));
    }
    subrs_text.extend_from_slice(b"ND\n");
    parts.subrs = subrs_text;
    let mut charstrings = glyph(".notdef", &encrypted(&notdef()));
    for (name, plain) in glyphs {
        charstrings.extend(glyph(name, &encrypted(plain)));
    }
    parts.charstrings = charstrings;
    parts
}

fn judged(parts: &Parts) -> Judged {
    let (program, portions) = parts.program();
    let judged = judge(&program, portions);
    let structure = super::super::judge(&program, portions);
    assert!(
        structure.conforms(),
        "the fixture's structure conforms: {:?}",
        structure.departures
    );
    judged
}

fn faults(parts: &Parts) -> Vec<Fault> {
    judged(parts).departures.iter().map(|d| d.fault).collect()
}

/// One glyph `A` under `subrs`.
fn one(a: Vec<u8>, subrs: &[Vec<u8>]) -> Vec<Fault> {
    faults(&program(&[("A", a)], subrs, ""))
}

#[test]
fn the_books_c_conforms() {
    // Section 6.6 (pages 58 and 59) builds this charstring byte by byte.
    let judged = judged(&program(&[("C", hex(BOOK_C))], &[], ""));
    assert!(judged.conforms(), "{:?}", judged.departures);
    assert_eq!(judged.reach, Reach::Whole { glyphs: 2 });
    assert!(judged.work > 30, "every number and command is counted");
}

/// Section 8.1's Example 1 (pages 69 and 70), its omitted path a square, under the four first
/// `Subrs` entries and its own entry 4.
fn example_one(entry: u8) -> (Vec<u8>, Vec<Vec<u8>>) {
    let e = [
        op(&[40, 575], &[HSBW]),
        op(&[0, 32], &[HSTEM]),
        op(&[350, 32], &[HSTEM]),
        op(&[668, 32], &[HSTEM]),
        op(&[421, 36], &[VSTEM]),
        op(&[359, 26], &[VSTEM]),
        op(&[86, 97], &[VSTEM]),
        op(&[0], &[HMOVETO]),
        op(&[100], &[HLINETO]),
        op(
            &[i32::from(entry), 1, 3],
            &[ESCAPE, 16, ESCAPE, 17, CALLSUBR],
        ),
        op(&[100], &[VLINETO]),
        vec![CLOSEPATH, ENDCHAR],
    ]
    .concat();
    let mut subrs = first_four();
    subrs.push(
        [
            op(&[0, 26], &[HSTEM]),
            op(&[674, 26], &[HSTEM]),
            op(&[86, 97], &[VSTEM]),
            vec![RETURN],
        ]
        .concat(),
    );
    (e, subrs)
}

const OTHER_SUBRS: &str = "/OtherSubrs [{} {} {} {}] def\n";

#[test]
fn section_8_1s_hint_replacement_conforms() {
    let (e, subrs) = example_one(4);
    let parts = program(&[("E", e)], &subrs, OTHER_SUBRS);
    let judged = judged(&parts);
    assert!(judged.conforms(), "{:?}", judged.departures);
}

#[test]
fn hint_replacement_is_held_to_section_8_1() {
    // Page 69: the subroutine is at an index other than 0 to 3, and holds stem hints only.
    let (e, subrs) = example_one(2);
    let found = faults(&program(&[("E", e)], &subrs, OTHER_SUBRS));
    assert!(found.contains(&Fault::HintSubrIndex(2)), "{found:?}");
    let (e, mut subrs) = example_one(4);
    subrs[4] = [op(&[10], &[HLINETO]), vec![RETURN]].concat();
    let found = faults(&program(&[("E", e)], &subrs, OTHER_SUBRS));
    assert_eq!(found, [Fault::HintSubrCommand(u16::from(HLINETO))]);
    // Page 68: a font calling entries 0 to 3 includes OtherSubrs.
    let (e, subrs) = example_one(4);
    assert_eq!(
        faults(&program(&[("E", e)], &subrs, "")),
        [Fault::OtherSubrsAbsent]
    );
    // Page 78: the first four entries are the section's sequences.
    let (e, mut subrs) = example_one(4);
    subrs[3] = op(&[0, 0], &[RLINETO, RETURN]);
    assert_eq!(
        faults(&program(&[("E", e)], &subrs, OTHER_SUBRS)),
        [Fault::FirstSubrs(3)]
    );
}

/// Section 8.3's worked example (pages 75 to 77): two curves from (100, -10) joining at (150, 0)
/// and ending at (200, -10), in the Flex form, after `hsbw` places the point at (100, -10)'s x
/// and an `rmoveto` takes it down.
fn flex_glyph(points: &[(i32, i32)]) -> Vec<u8> {
    let mut out = [
        op(&[100, 400], &[HSBW]),
        op(&[0, -10], &[RMOVETO]),
        op(&[1], &[CALLSUBR]),
    ]
    .concat();
    for (dx, dy) in points {
        out.extend(op(&[*dx, *dy], &[RMOVETO]));
        out.extend(op(&[2], &[CALLSUBR]));
    }
    out.extend(op(&[50, 200, -10, 0], &[CALLSUBR]));
    out.extend([CLOSEPATH, ENDCHAR]);
    out
}

const BOOK_FLEX: [(i32, i32); 7] = [
    (50, 0),
    (-35, 0),
    (10, 10),
    (25, 0),
    (25, 0),
    (10, -10),
    (15, 0),
];

#[test]
fn section_8_3s_flex_conforms_where_blueshift_is_above_its_height() {
    // Page 77: a feature 10 units tall asks BlueShift 11.
    let parts = program(
        &[("F", flex_glyph(&BOOK_FLEX))],
        &first_four(),
        &format!("{OTHER_SUBRS}/BlueShift 11 def\n"),
    );
    let judged = judged(&parts);
    assert!(judged.conforms(), "{:?}", judged.departures);
}

#[test]
fn flex_is_held_to_section_8_3() {
    let under = |points: &[(i32, i32)], private: &str| {
        faults(&program(
            &[("F", flex_glyph(points))],
            &first_four(),
            &format!("{OTHER_SUBRS}{private}"),
        ))
    };
    // Page 74: BlueShift's default 7 is below the feature's 10 units.
    assert_eq!(
        under(&BOOK_FLEX, ""),
        [Fault::Flex(FlexShape::BlueShift(10))]
    );
    // Page 72: the outer ends level.
    let mut tilted = BOOK_FLEX;
    tilted[6] = (15, 3);
    assert_eq!(
        under(&tilted, "/BlueShift 11 def\n"),
        [Fault::Flex(FlexShape::OuterNotAligned)]
    );
    // Page 72: no taller than 20 units.
    let mut tall = BOOK_FLEX;
    tall[2] = (10, 30);
    tall[5] = (10, -30);
    assert_eq!(
        under(&tall, "/BlueShift 40 def\n"),
        [Fault::Flex(FlexShape::Tall(30))]
    );
    // Pages 75 and 76: seven points.
    assert_eq!(
        under(&BOOK_FLEX[..6], "/BlueShift 11 def\n"),
        [Fault::FlexPoints { moves: 6, calls: 6 }]
    );
}

#[test]
fn the_outline_opens_with_hsbw_and_ends_with_endchar() {
    // Pages 50 and 51.
    let square = [
        op(&[0, 0], &[RMOVETO]),
        op(&[10], &[HLINETO]),
        vec![CLOSEPATH],
    ]
    .concat();
    assert_eq!(
        one([square.clone(), vec![ENDCHAR]].concat(), &[]),
        [Fault::SidebearingNotFirst(u16::from(RMOVETO))]
    );
    let headed = [op(&[0, 500], &[HSBW]), square].concat();
    assert_eq!(one(headed.clone(), &[]), [Fault::NoEndchar]);
    assert_eq!(
        one([headed.clone(), vec![ENDCHAR], op(&[1], &[])].concat(), &[]),
        [Fault::AfterEndchar]
    );
    assert_eq!(
        one([headed, op(&[0, 500], &[HSBW, ENDCHAR])].concat(), &[]),
        [Fault::SidebearingTwice]
    );
}

#[test]
fn each_command_takes_the_operands_its_definition_states() {
    // Section 6.4 (page 52): rlineto takes two.
    let a = [
        op(&[0, 500], &[HSBW]),
        op(&[1, 2, 3], &[RLINETO]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(
        one(a, &[]),
        [Fault::Arguments {
            command: u16::from(RLINETO),
            found: 3
        }]
    );
    // Section 6.3 (page 49): 2 is a value Appendix 2 does not list.
    let a = [op(&[0, 500], &[HSBW]), vec![2, ENDCHAR]].concat();
    assert_eq!(one(a, &[]), [Fault::UnknownCommand(2)]);
    // Section 6.1 (page 47): 24 numbers at most.
    let a = [op(&[0, 500], &[HSBW]), op(&[1; 25], &[ENDCHAR])].concat();
    assert_eq!(one(a, &[]), [Fault::StackOverflow]);
    // Section 6.2's note (page 48): a number past 32 000 is divided below it.
    let divided = [
        op(&[0, 500], &[HSBW]),
        op(&[64_000, 4], &[ESCAPE, 12, HMOVETO]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(divided, &[]), []);
    let undivided = [
        op(&[0, 500], &[HSBW]),
        op(&[64_000], &[HMOVETO]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(undivided, &[]), [Fault::LargeNumber]);
    let by_zero = [
        op(&[0, 500], &[HSBW]),
        op(&[1, 0], &[ESCAPE, 12, HMOVETO]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(by_zero, &[]), [Fault::DivideByZero]);
}

#[test]
fn subroutines_return_and_nest_ten_deep() {
    let head = op(&[0, 500], &[HSBW]);
    let call = |n: i32| op(&[n], &[CALLSUBR]);
    // Page 67: a subroutine ends with return.
    let subrs = vec![op(&[0, 0], &[RMOVETO])];
    assert_eq!(
        one([head.clone(), call(0), vec![ENDCHAR]].concat(), &subrs),
        [Fault::SubroutineWithoutReturn]
    );
    let subrs = vec![vec![ENDCHAR]];
    assert_eq!(
        one([head.clone(), call(0)].concat(), &subrs),
        [Fault::SubroutineWithoutReturn]
    );
    // Page 55: an index Subrs holds.
    assert_eq!(
        one(
            [head.clone(), call(7), vec![ENDCHAR]].concat(),
            &[vec![RETURN]]
        ),
        [Fault::SubroutineOutside(7)]
    );
    // Page 55: return outside a subroutine.
    assert_eq!(
        one([head.clone(), vec![RETURN, ENDCHAR]].concat(), &[]),
        [Fault::ReturnOutsideSubroutine]
    );
    // Pages 55 and 68: ten deep, and no deeper. Entry k calls k + 1; the last returns.
    let chain = |levels: i32| -> Vec<Vec<u8>> {
        (0..levels)
            .map(|k| {
                if k + 1 < levels {
                    [call(k + 1), vec![RETURN]].concat()
                } else {
                    vec![RETURN]
                }
            })
            .collect()
    };
    assert_eq!(
        one([head.clone(), call(0), vec![ENDCHAR]].concat(), &chain(10)),
        []
    );
    assert_eq!(
        one([head, call(0), vec![ENDCHAR]].concat(), &chain(11)),
        [Fault::NestedTooDeep]
    );
}

#[test]
fn pop_and_setcurrentpoint_follow_callothersubr() {
    let head = op(&[0, 500], &[HSBW]);
    // Page 68: pops follow the call, no more than its arguments.
    let a = [
        head.clone(),
        op(
            &[5, 1, 9],
            &[ESCAPE, 16, ESCAPE, 17, ESCAPE, 17, HMOVETO, ENDCHAR],
        ),
    ]
    .concat();
    assert_eq!(
        one(a, &[]),
        [
            Fault::TooManyPops,
            Fault::Arguments {
                command: u16::from(HMOVETO),
                found: 2
            }
        ]
    );
    let a = [head.clone(), vec![ESCAPE, 17], op(&[], &[HMOVETO, ENDCHAR])].concat();
    assert_eq!(one(a, &[]), [Fault::PopAlone]);
    // Page 56: setcurrentpoint only with OtherSubrs' results.
    let a = [head, op(&[1, 2], &[ESCAPE, 33, ENDCHAR])].concat();
    assert_eq!(one(a, &[]), [Fault::SetCurrentPointAlone]);
}

#[test]
fn hstem3_is_held_to_its_restrictions() {
    // Page 53: equal outer widths and evenly spaced centres; and no hstem beside it.
    let head = op(&[0, 500], &[HSBW]);
    let even = [
        head.clone(),
        op(&[0, 20, 100, 30, 210, 20], &[ESCAPE, 2]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(even.clone(), &[]), []);
    let uneven = [
        head.clone(),
        op(&[0, 20, 100, 30, 210, 25], &[ESCAPE, 2]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(uneven, &[]), [Fault::StemThreeUneven(0x0c02)]);
    let mixed = [
        head,
        op(&[0, 20], &[HSTEM]),
        op(&[0, 20, 100, 30, 210, 20], &[ESCAPE, 2]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(mixed, &[]), [Fault::StemFormsMixed(0x0c02)]);
}

#[test]
fn dotsections_pair_and_counter_control_comes_first() {
    let head = op(&[0, 500], &[HSBW]);
    // Section 8.2 (page 71).
    let a = [
        head.clone(),
        op(&[0, 120], &[RMOVETO, ESCAPE, 0, CLOSEPATH, ENDCHAR]),
    ]
    .concat();
    assert_eq!(one(a, &[]), [Fault::DotsectionUnpaired]);
    // Technical Note #5015 section 2.2 (page 9): straight after hsbw, 12s ended by one 13.
    let a = [head.clone(), op(&[1, 1, 13], &[ESCAPE, 16]), vec![ENDCHAR]].concat();
    assert_eq!(one(a, &[]), []);
    let a = [
        head.clone(),
        op(&[0], &[HMOVETO]),
        op(&[1, 1, 13], &[ESCAPE, 16]),
        vec![ENDCHAR],
    ]
    .concat();
    assert_eq!(one(a, &[]), [Fault::CounterControl(CounterOrder::Late)]);
    let a = [head, op(&[1, 1, 12], &[ESCAPE, 16]), vec![ENDCHAR]].concat();
    assert_eq!(one(a, &[]), [Fault::CounterControl(CounterOrder::Unended)]);
}

#[test]
fn seac_names_standard_encoding_components_the_font_holds() {
    // Pages 50 and 51: A (65) and acute (194), asb the accent's sidebearing, and the same hsbw.
    let base = [op(&[20, 600], &[HSBW]), vec![ENDCHAR]].concat();
    let accent = [op(&[30, 300], &[HSBW]), vec![ENDCHAR]].concat();
    let seac = |asb: i32, achar: i32, sbx: i32| {
        [
            op(&[sbx, 600], &[HSBW]),
            op(&[asb, 100, 200, 65, achar], &[ESCAPE, 6]),
        ]
        .concat()
    };
    let font = |aacute: Vec<u8>| {
        faults(&program(
            &[
                ("A", base.clone()),
                ("acute", accent.clone()),
                ("Aacute", aacute),
            ],
            &[],
            "",
        ))
    };
    assert_eq!(font(seac(30, 194, 20)), []);
    assert_eq!(font(seac(31, 194, 20)), [Fault::SeacSidebearing]);
    assert_eq!(font(seac(30, 194, 21)), [Fault::SeacWidth]);
    assert_eq!(font(seac(30, 195, 20)), [Fault::SeacComponentMissing(195)]);
    assert_eq!(font(seac(30, 1, 20)), [Fault::SeacCode(1)]);
}

#[test]
fn a_program_past_its_budget_is_named_and_not_refused() {
    // Each glyph runs past its few numbers only through subroutines: here the budget is spent
    // in the second glyph.
    let parts = program(&[("C", hex(BOOK_C))], &[], "");
    let (program, portions) = parts.program();
    let judged = judge_within(&program, portions, 10);
    assert_eq!(
        judged.reach,
        Reach::PastBudget {
            judged: 1,
            glyphs: 2
        }
    );
    assert_eq!(judged.work, 10);
    assert!(!judged.conforms());
}

#[test]
fn a_program_without_a_private_dictionary_is_not_located() {
    let mut parts = conforming();
    parts.private.clear();
    let (mut program, portions) = parts.program();
    program.truncate(portions.clear);
    let judged = judge(&program, portions);
    assert_eq!(judged.reach, Reach::NotLocated);
}

/// A departure past the number kept is counted without a copy of the glyph's name.
#[test]
fn a_departure_past_the_number_kept_copies_no_name() {
    let name = "n".repeat(100_000);
    // `hsbw`, then a thousand `rlineto` with no operand each.
    let mut body = op(&[0, 500], &[13]);
    body.extend([5].repeat(1000));
    body.push(14);
    let (program, portions) = program(&[(&name, body)], &[], "").program();
    let (judged, copied) = crate::cost::of("glyph names copied", || judge(&program, portions));
    assert!(judged.count() >= 1000, "{}", judged.count());
    assert!(copied <= 64, "{copied} names copied");
}
