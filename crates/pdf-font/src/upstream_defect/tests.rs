//! The interpreter defects of review 2345, each twice: once as the dependency draws it today,
//! which is the reproducer its draft under `doc/upstream/` carries, and once as this crate refuses
//! it, with `.notdef` drawn and the refusal naming the defect (A1264, ADR 4027).
//!
//! **The reproducing tests assert the defect.** Each passes while the locked `read-fonts` draws the
//! glyph wrong, and fails the day a release fixes it; that failure is the signal to retire the
//! refusal beside it (`crate::upstream_defect`) and to turn the test into one of the right outline.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, its sums are a few hundred, and \
              its coordinates are small integers carried exactly"
)]

use std::time::Duration;

use skrifa::outline::OutlinePen;

use super::Defect;
use crate::Code;
use crate::fixture::document_of;
use crate::loading::LoadedFont;
use crate::type1::tests::{CALLSUBR, ENDCHAR, HSBW, RETURN, number, program_with};

/// Type 1 charstring operators (Adobe Type 1 Font Format, section 6.4); an escaped one is 12 and
/// its second byte.
const RLINETO: u8 = 5;
const CLOSEPATH: u8 = 9;
const RMOVETO: u8 = 21;
const ESCAPE: u8 = 12;
const SEAC: u8 = 6;
const CALLOTHERSUBR: u8 = 16;
const POP: u8 = 17;
const SETCURRENTPOINT: u8 = 33;
const HSTEM: u8 = 1;

/// One drawn command: its kind and its end point.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    Move(f32, f32),
    Line(f32, f32),
    Curve(f32, f32),
    Close,
}

/// A pen that keeps what it is sent.
#[derive(Default)]
struct Recorded(Vec<Command>);

impl OutlinePen for Recorded {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Command::Move(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Command::Line(x, y));
    }
    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.0.push(Command::Curve(x, y));
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.0.push(Command::Curve(x, y));
    }
    fn close(&mut self) {
        self.0.push(Command::Close);
    }
}

/// The end point of a command that has one.
fn point(command: Command) -> Option<(f32, f32)> {
    match command {
        Command::Move(x, y) | Command::Line(x, y) | Command::Curve(x, y) => Some((x, y)),
        Command::Close => None,
    }
}

/// `values` as charstring numbers, then the one-byte `operator`.
fn op(values: &[i32], operator: u8) -> Vec<u8> {
    let mut out: Vec<u8> = values.iter().flat_map(|value| number(*value)).collect();
    out.push(operator);
    out
}

/// `values` as charstring numbers, then the escaped operator 12 `second`.
fn escaped(values: &[i32], second: u8) -> Vec<u8> {
    let mut out = op(values, ESCAPE);
    out.push(second);
    out
}

/// A `.notdef` that draws a 400 × 700 box after `0 500 hsbw`.
fn boxed_notdef() -> Vec<u8> {
    [
        op(&[0, 500], HSBW),
        op(&[0, 700], RLINETO),
        op(&[400, 0], RLINETO),
        op(&[0, -700], RLINETO),
        vec![CLOSEPATH, ENDCHAR],
    ]
    .concat()
}

/// A Type 1 program of `.notdef` (a box), `A` and `extra` glyphs, loaded as an embedded simple
/// font whose built-in encoding sends code 65 to `A`; and the program's bytes.
fn type1_font(a: &[u8], extra: &[(&str, Vec<u8>)], subrs: &[Vec<u8>]) -> (LoadedFont, Vec<u8>) {
    let notdef = boxed_notdef();
    let mut glyphs: Vec<(&str, &[u8])> = vec![(".notdef", &notdef), ("A", a)];
    glyphs.extend(extra.iter().map(|(name, body)| (*name, body.as_slice())));
    type1_font_of(&glyphs, subrs)
}

/// A Type 1 program of exactly `glyphs`, loaded as [`type1_font`] loads its own; and its bytes.
fn type1_font_of(glyphs: &[(&str, &[u8])], subrs: &[Vec<u8>]) -> (LoadedFont, Vec<u8>) {
    let data = program_with(glyphs, subrs);
    let widths = ["500"; 256].join(" ");
    let font_object = format!(
        "1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture \
         /FirstChar 0 /LastChar 255 /Widths [{widths}] \
         /FontDescriptor << /Type /FontDescriptor /FontName /Fixture /Flags 32 \
         /FontFile 2 0 R >> >>\nendobj\n"
    );
    let mut stream = format!("2 0 obj\n<< /Length {} >>\nstream\n", data.len()).into_bytes();
    stream.extend_from_slice(&data);
    stream.extend_from_slice(b"\nendstream\nendobj\n");
    let (document, dict) = document_of(&[font_object.as_bytes(), &stream]);
    let font = LoadedFont::load(&document, &dict, "F1").expect("the fixture font loads");
    assert!(!font.is_substituted(), "the embedded program is drawn");
    (font, data)
}

/// The glyph index `read-fonts` gives the glyph `name` of `data`, and that program parsed.
fn type1_glyph(data: &[u8], name: &str) -> (crate::type1::Program, u16) {
    let program = crate::type1::Program::parse(data).expect("the fixture parses");
    let glyph = program
        .glyph_names()
        .iter()
        .position(|named| named == name)
        .and_then(|at| u16::try_from(at).ok())
        .expect("the program holds the glyph");
    (program, glyph)
}

/// What the dependency draws for the Type 1 glyph `name` of `data` today.
fn type1_drawn(data: &[u8], name: &str) -> Result<Vec<Command>, crate::type1::Type1Error> {
    let (program, glyph) = type1_glyph(data, name);
    let mut pen = Recorded::default();
    program.draw(glyph, &mut pen)?;
    Ok(pen.0)
}

/// The code `A` is shown by in the Type 1 fixtures, and the code `exclam` is in the CFF ones.
const CODE_A: Code = Code::single_byte(65);
const CODE_EXCLAM: Code = Code::single_byte(33);

/// Asserts that `code` of `font` draws `.notdef` in its glyph's place, and that the refusal names
/// `defect` by its draft.
fn assert_stood_in(font: &LoadedFont, code: Code, defect: Defect) {
    let refused = font
        .outline_refusal(code)
        .expect("the glyph is refused before the interpreter runs");
    assert!(
        refused.drawn_as_notdef,
        "and .notdef stands in: {refused:?}"
    );
    assert_eq!(
        refused.reason,
        format!("{defect}; .notdef is drawn in its place")
    );
    assert!(
        refused.reason.contains(defect.draft()) && refused.reason.contains(".notdef is drawn"),
        "the reason names the defect's draft and the stand-in: {}",
        refused.reason
    );
    // Every fixture's `.notdef` is a 400 × 700 box from the origin, and no other glyph is.
    let hull = font
        .outline(code)
        .expect("the code draws .notdef")
        .hull()
        .expect("a box has a hull");
    let corners = [hull.min.x, hull.min.y, hull.max.x, hull.max.y];
    assert!(
        corners
            .iter()
            .zip([0.0, 0.0, 0.4, 0.7])
            .all(|(got, want)| (got - want).abs() < 1e-5),
        "what the code draws is the program's .notdef: {corners:?}"
    );
    assert_eq!(font.notdef_stand_in(code), Some(refused));
}

// ---------------------------------------------------------------------------------------------
// 2345-T01: a flex in a seac accent ends in setcurrentpoint without the accent's offset.
// ---------------------------------------------------------------------------------------------

/// `tilde` (`StandardEncoding` 196): `20 500 hsbw 0 100 rmoveto`, the chapter 8 flex through
/// `OtherSubrs` 1, 2 and 0 ending at (90, 100) in its own character space, then `0 50 rlineto
/// closepath endchar`.
fn flexed_tilde() -> Vec<u8> {
    let mut body = [op(&[20, 500], HSBW), op(&[0, 100], RMOVETO)].concat();
    body.extend(escaped(&[0, 1], CALLOTHERSUBR));
    for (dx, dy) in [
        (10, 0),
        (10, 10),
        (10, 0),
        (10, -10),
        (10, -10),
        (10, 0),
        (10, 10),
    ] {
        body.extend(op(&[dx, dy], RMOVETO));
        body.extend(escaped(&[0, 2], CALLOTHERSUBR));
    }
    body.extend(escaped(&[50, 90, 100, 3, 0], CALLOTHERSUBR));
    body.extend(escaped(&[], POP));
    body.extend(escaped(&[], POP));
    body.extend(escaped(&[], SETCURRENTPOINT));
    body.extend(op(&[0, 50], RLINETO));
    body.extend([CLOSEPATH, ENDCHAR]);
    body
}

/// `n` (`StandardEncoding` 110): a 100-unit square at the origin.
fn square_n() -> Vec<u8> {
    [
        op(&[0, 500], HSBW),
        op(&[100, 0], RLINETO),
        op(&[0, 100], RLINETO),
        op(&[-100, 0], RLINETO),
        vec![CLOSEPATH, ENDCHAR],
    ]
    .concat()
}

/// `A` as `0 600 hsbw 20 adx 0 110 196 seac`: `n` with `tilde` placed `adx − 20` across.
fn accented(adx: i32) -> Vec<u8> {
    [op(&[0, 600], HSBW), escaped(&[20, adx, 0, 110, 196], SEAC)].concat()
}

/// The accent's subpath of a seac's drawing: the base is drawn first, so it is the second.
fn accent_points(commands: &[Command]) -> Vec<(f32, f32)> {
    let starts: Vec<usize> = commands
        .iter()
        .enumerate()
        .filter(|(_, command)| matches!(command, Command::Move(..)))
        .map(|(at, _)| at)
        .collect();
    commands[starts[1]..]
        .iter()
        .filter_map(|c| point(*c))
        .collect()
}

fn t01_program(adx: i32) -> (LoadedFont, Vec<u8>) {
    type1_font(
        &accented(adx),
        &[("n", square_n()), ("tilde", flexed_tilde())],
        &[],
    )
}

/// The reproducer of `doc/upstream/read-fonts-seac-accent-setcurrentpoint.md`.
#[test]
fn upstream_t01_a_seac_accent_loses_its_offset_at_setcurrentpoint() {
    let (_, data) = t01_program(200);
    let alone = type1_drawn(&data, "tilde").expect("the accent draws");
    let alone: Vec<(f32, f32)> = alone.iter().filter_map(|c| point(*c)).collect();
    let composite = accent_points(&type1_drawn(&data, "A").expect("the composite draws"));
    let first = (composite[0].0 - alone[0].0, composite[0].1 - alone[0].1);
    let last = (
        composite.last().expect("a point").0 - alone.last().expect("a point").0,
        composite.last().expect("a point").1 - alone.last().expect("a point").1,
    );
    assert_ne!(first, (0.0, 0.0), "the accent is placed away from the base");
    // The Type 1 Font Format makes setcurrentpoint's operands absolute in the accent's own
    // character space, so the point after it moves with the accent like every other point and
    // `last` equals `first`. The locked read-fonts assigns the point without the placement, so the
    // segment after the flex is drawn where the accent alone draws it. When this fails, upstream
    // has fixed 2345-T01: retire `Defect::AccentPointWithoutOffset`.
    assert_eq!(
        last,
        (0.0, 0.0),
        "read-fonts draws the segment after setcurrentpoint unplaced (2345-T01)"
    );
}

#[test]
fn a_seac_accent_placed_away_whose_flex_sets_the_point_draws_notdef_and_says_so() {
    let (font, data) = t01_program(200);
    assert_stood_in(&font, CODE_A, Defect::AccentPointWithoutOffset);
    // The components drawn alone, and a placement that moves nothing, are drawn as they are.
    for name in ["tilde", "n"] {
        let (program, glyph) = type1_glyph(&data, name);
        assert_eq!(program.upstream_defect(&data, glyph), None, "{name}");
    }
    let (font, _) = t01_program(20);
    assert_eq!(
        font.outline_refusal(CODE_A),
        None,
        "adx = asb places the accent at the origin"
    );
}

// ---------------------------------------------------------------------------------------------
// 2345-T08: the OtherSubrs pop protocol is not modelled.
// ---------------------------------------------------------------------------------------------

/// Subroutines 0 to 7, each `return` but 7, which holds one stem hint.
fn hint_subrs() -> Vec<Vec<u8>> {
    let mut subrs = vec![vec![RETURN]; 7];
    subrs.push([op(&[0, 10], HSTEM), vec![RETURN]].concat());
    subrs
}

/// `0 600 hsbw 0 0 rmoveto <below> 7 1 3 callothersubr pop callsubr <after> rlineto 0 100
/// rlineto closepath endchar`: hint replacement selecting subroutine 7, with `below` on the stack
/// under its argument.
fn hint_replaced(below: &[i32], after: &[i32]) -> Vec<u8> {
    let mut body = [op(&[0, 600], HSBW), op(&[0, 0], RMOVETO)].concat();
    let mut arguments = below.to_vec();
    arguments.extend([7, 1, 3]);
    body.extend(escaped(&arguments, CALLOTHERSUBR));
    body.extend(escaped(&[], POP));
    body.extend(op(&[], CALLSUBR));
    body.extend(op(after, RLINETO));
    body.extend(op(&[0, 100], RLINETO));
    body.extend([CLOSEPATH, ENDCHAR]);
    body
}

/// The reproducer of `doc/upstream/read-fonts-othersubrs-pop.md`.
#[test]
fn upstream_t08_pop_does_not_return_an_othersubrs_result() {
    let (_, data) = type1_font(&hint_replaced(&[5], &[0]), &[], &hint_subrs());
    // Chapter 8's protocol: `pop` moves OtherSubr 3's result, `subr#` (7), to the BuildChar stack;
    // `callsubr` calls subroutine 7, and the 5 left below draws `5 0 rlineto`, a line to (5, 0).
    // The locked read-fonts drops the argument and calls subroutine 5 instead, and its
    // `rlineto` then finds one operand. When this fails, upstream has fixed 2345-T08: retire
    // `Defect::OtherSubrResults`.
    // The assertion is the draft's recorded wrong outline and nothing looser, so that a fixture
    // that no longer draws, or a defect that changes shape, fails here as a fix would (review
    // 2488's X06): a move to (0, 0), the `0 100 rlineto` read as a line to (0, 100), and the close.
    let drawn = type1_drawn(&data, "A").expect(
        "the locked read-fonts draws the glyph; an error is neither the defect's shape nor its fix",
    );
    assert_eq!(
        drawn,
        [
            Command::Move(0.0, 0.0),
            Command::Line(0.0, 100.0),
            Command::Close
        ],
        "read-fonts no longer draws the shape doc/upstream/read-fonts-othersubrs-pop.md records \
         (2345-T08)"
    );
}

#[test]
fn a_pop_of_a_dropped_result_draws_notdef_and_says_so() {
    let (font, _) = type1_font(&hint_replaced(&[5], &[0]), &[], &hint_subrs());
    assert_stood_in(&font, CODE_A, Defect::OtherSubrResults);
}

#[test]
fn hint_replacement_on_an_empty_stack_is_drawn() {
    // Every hinted Type 1 font's shape, which the interpreter reaches through its stale slot.
    let (font, data) = type1_font(&hint_replaced(&[], &[5, 0]), &[], &hint_subrs());
    assert_eq!(font.outline_refusal(CODE_A), None);
    let drawn = type1_drawn(&data, "A").expect("the glyph draws");
    assert_eq!(drawn.get(1), Some(&Command::Line(5.0, 0.0)));
}

// ---------------------------------------------------------------------------------------------
// 2345-T04, Type 1: endchar inside a subroutine does not end the glyph.
// ---------------------------------------------------------------------------------------------

/// `0 600 hsbw 0 0 rmoveto 100 0 rlineto 0 callsubr 0 100 rlineto closepath endchar`, where
/// subroutine 0 is `closepath endchar`: the glyph ends at the call.
fn ended_in_subroutine() -> (Vec<u8>, Vec<Vec<u8>>) {
    let a = [
        op(&[0, 600], HSBW),
        op(&[0, 0], RMOVETO),
        op(&[100, 0], RLINETO),
        op(&[0], CALLSUBR),
        op(&[0, 100], RLINETO),
        vec![CLOSEPATH, ENDCHAR],
    ]
    .concat();
    (a, vec![vec![CLOSEPATH, ENDCHAR]])
}

/// The Type 1 reproducer of `doc/upstream/read-fonts-endchar-in-subroutine.md`.
#[test]
fn upstream_t04_type1_endchar_in_a_subroutine_does_not_end_the_glyph() {
    let (a, subrs) = ended_in_subroutine();
    let (_, data) = type1_font(&a, &[], &subrs);
    let drawn = type1_drawn(&data, "A").expect("the glyph draws");
    // The glyph ends inside subroutine 0, after one line. The locked read-fonts returns to the
    // caller and draws `0 100 rlineto` too. When this fails, upstream has fixed 2345-T04.
    let lines = drawn
        .iter()
        .filter(|c| matches!(c, Command::Line(..)))
        .count();
    assert_eq!(
        lines, 2,
        "read-fonts draws past the endchar (2345-T04): {drawn:?}"
    );
}

#[test]
fn a_type1_endchar_in_a_subroutine_with_bytes_after_draws_notdef_and_says_so() {
    let (a, subrs) = ended_in_subroutine();
    let (font, _) = type1_font(&a, &[], &subrs);
    assert_stood_in(&font, CODE_A, Defect::EndcharInsideCall);
}

/// Review 2471's M05, ADR 9203: where the glyph refused is `.notdef` itself — here a code naming
/// a glyph the program lacks, which §9.6.5.2 sends to `.notdef`, whose own charstring reaches
/// 2345-T04 — nothing stands in, the code draws nothing and is not a stand-in, and its refusal
/// says nothing is drawn rather than that `.notdef` was.
#[test]
fn a_refused_notdef_says_nothing_is_drawn_in_its_place() {
    let (ended, subrs) = ended_in_subroutine();
    let a = op(&[0, 600], HSBW);
    let a = [a, vec![ENDCHAR]].concat();
    let (font, _) = type1_font_of(&[(".notdef", &ended), ("A", &a)], &subrs);
    let code_b = Code::single_byte(66);
    assert!(font.outline(code_b).is_none(), "nothing is drawn");
    let refused = font
        .outline_refusal(code_b)
        .expect(".notdef is refused before the interpreter runs");
    assert!(!refused.drawn_as_notdef, "{refused:?}");
    assert_eq!(
        refused.reason,
        format!(
            "{}; the refused glyph is .notdef itself, so nothing is drawn",
            Defect::EndcharInsideCall
        )
    );
    assert_eq!(font.notdef_stand_in(code_b), None);
}

// ---------------------------------------------------------------------------------------------
// The CFF twins: 2345-T02 and T04.
// ---------------------------------------------------------------------------------------------

/// A CFF INDEX with four-byte offsets.
fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = u16::try_from(items.len())
        .expect("small")
        .to_be_bytes()
        .to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut offset = 1u32;
    out.extend_from_slice(&offset.to_be_bytes());
    for item in items {
        offset += u32::try_from(item.len()).expect("small");
        out.extend_from_slice(&offset.to_be_bytes());
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

/// A bare CFF of `.notdef` (a box), `space` and `exclam` under the predefined `ISOAdobe` charset,
/// `exclam` given, with the global subroutines given.
fn cff(exclam: &[u8], global: &[Vec<u8>]) -> Vec<u8> {
    // `0 0 rmoveto 0 700 rlineto 400 0 rlineto 0 -700 rlineto endchar`.
    let notdef = vec![
        139, 139, 21, 139, 249, 80, 5, 248, 36, 139, 5, 139, 253, 80, 5, 14,
    ];
    let glyphs = index(&[notdef, vec![14], exclam.to_vec()]);
    let name = index(&[b"Fixture".to_vec()]);
    let strings = index(&[]);
    let global = index(global);
    let charstrings_at = 4 + name.len() + 2 + 1 + 2 * 4 + 6 + strings.len() + global.len();
    let mut top = vec![29];
    top.extend_from_slice(&i32::try_from(charstrings_at).expect("small").to_be_bytes());
    top.push(17);
    let mut out = vec![1, 0, 4, 4];
    out.extend_from_slice(&name);
    out.extend_from_slice(&index(&[top]));
    out.extend_from_slice(&strings);
    out.extend_from_slice(&global);
    assert_eq!(
        out.len(),
        charstrings_at,
        "the Top DICT's offset is the INDEX's"
    );
    out.extend_from_slice(&glyphs);
    out
}

/// [`cff`] loaded as an embedded simple font under `/FontFile3` `/Type1C`.
fn cff_font(program: &[u8]) -> LoadedFont {
    let font_object = b"1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture \
        /FirstChar 33 /LastChar 33 /Widths [500] /FontDescriptor << /Type /FontDescriptor \
        /FontName /Fixture /Flags 32 /FontFile3 2 0 R >> >>\nendobj\n";
    let mut stream = format!(
        "2 0 obj\n<< /Subtype /Type1C /Length {} >>\nstream\n",
        program.len()
    )
    .into_bytes();
    stream.extend_from_slice(program);
    stream.extend_from_slice(b"\nendstream\nendobj\n");
    let (document, dict) = document_of(&[font_object, &stream]);
    let font = LoadedFont::load(&document, &dict, "F1").expect("the fixture font loads");
    assert!(!font.is_substituted(), "the embedded program is drawn");
    font
}

/// What the dependency draws for glyph 2, `exclam`, of `program` today.
fn cff_drawn(program: &[u8]) -> Vec<Command> {
    let mut pen = Recorded::default();
    crate::cff::draw(program, 2, &mut pen).expect("the glyph draws");
    pen.0
}

/// `0 0 rmoveto 10 20 add 0 rlineto endchar`: Technical Note #5177 section 4.4's `add` computes
/// the line's 30.
const ADDED: [u8; 10] = [139, 139, 21, 149, 159, 12, 10, 139, 5, 14];

/// The reproducer of `doc/upstream/read-fonts-type2-arithmetic-operators.md`.
#[test]
fn upstream_t02_type2_add_is_not_implemented() {
    let drawn = cff_drawn(&cff(&ADDED, &[]));
    // `add` leaves 30 on the stack, and `30 0 rlineto` draws a line to (30, 0). The locked
    // read-fonts clears the stack at `add`, so `rlineto` finds one operand. When this fails,
    // upstream has implemented section 4.4: retire `Defect::Type2Operator`.
    assert!(
        !drawn.contains(&Command::Line(30.0, 0.0)),
        "read-fonts does not draw the line to (30, 0) (2345-T02): {drawn:?}"
    );
}

#[test]
fn a_type2_arithmetic_operator_draws_notdef_and_says_so() {
    let font = cff_font(&cff(&ADDED, &[]));
    assert_stood_in(&font, CODE_EXCLAM, Defect::Type2Operator("add"));
}

/// `-107 callgsubr 100 100 rmoveto 50 hlineto endchar`, where global subroutine 0 is `endchar`.
const CALLED_THEN_DRAWN: [u8; 8] = [32, 29, 239, 239, 21, 189, 6, 14];

/// The CFF reproducer of `doc/upstream/read-fonts-endchar-in-subroutine.md`.
#[test]
fn upstream_t04_cff_endchar_in_a_subroutine_does_not_end_the_glyph() {
    let drawn = cff_drawn(&cff(&CALLED_THEN_DRAWN, &[vec![14]]));
    // Section 4.7 ends the glyph in the subroutine, so nothing is drawn. The locked read-fonts
    // draws the move and the line after the call. When this fails, upstream has fixed 2345-T04:
    // retire `Defect::EndcharInsideCall`.
    assert!(
        drawn.iter().any(|c| matches!(c, Command::Line(..))),
        "read-fonts draws past the endchar (2345-T04): {drawn:?}"
    );
}

#[test]
fn a_cff_endchar_in_a_subroutine_with_bytes_after_draws_notdef_and_says_so() {
    let font = cff_font(&cff(&CALLED_THEN_DRAWN, &[vec![14]]));
    assert_stood_in(&font, CODE_EXCLAM, Defect::EndcharInsideCall);
    // A subroutine ending the glyph with nothing after the call is drawn as it is.
    let font = cff_font(&cff(&[32, 29], &[vec![139, 139, 21, 239, 6, 14]]));
    assert_eq!(font.outline_refusal(CODE_EXCLAM), None);
    assert!(font.outline(CODE_EXCLAM).is_some());
}

#[test]
fn a_type1_program_with_such_a_glyph_is_not_written_as_cff() {
    // The writer draws each glyph through the same interpreter and writes what it draws, so the
    // displaced accent would be written into the program; it refuses the glyph by name instead.
    let (_, data) = t01_program(200);
    let system = crate::embed::SystemInfo {
        registry: b"Adobe".to_vec(),
        ordering: b"Identity".to_vec(),
        supplement: 0,
    };
    let refused = crate::type1::as_cid_keyed_cff(&data, &system)
        .expect_err("the program is refused")
        .to_string();
    assert!(
        refused.contains("(A): ")
            && refused.contains(&Defect::AccentPointWithoutOffset.to_string()),
        "the refusal names the glyph and the defect: {refused}"
    );
}

/// The faces this program ships and substitutes for an unembedded font are its own, so they are
/// proved free of the defects here, once, over their bytes, and the drawing path never walks
/// them (ADR 4027). The Foxit faces are bare CFF programs; the Liberation faces are `glyf` outlines,
/// which the charstring interpreter never reads.
#[test]
fn no_shipped_face_reaches_a_defect() {
    let faces: [(&str, &[u8]); 10] = [
        (
            "FoxitDingbats",
            include_bytes!("../../../../data/standard-fonts/FoxitDingbats.pfb"),
        ),
        (
            "FoxitFixed",
            include_bytes!("../../../../data/standard-fonts/FoxitFixed.pfb"),
        ),
        (
            "FoxitFixedBold",
            include_bytes!("../../../../data/standard-fonts/FoxitFixedBold.pfb"),
        ),
        (
            "FoxitFixedBoldItalic",
            include_bytes!("../../../../data/standard-fonts/FoxitFixedBoldItalic.pfb"),
        ),
        (
            "FoxitFixedItalic",
            include_bytes!("../../../../data/standard-fonts/FoxitFixedItalic.pfb"),
        ),
        (
            "FoxitSerif",
            include_bytes!("../../../../data/standard-fonts/FoxitSerif.pfb"),
        ),
        (
            "FoxitSerifBold",
            include_bytes!("../../../../data/standard-fonts/FoxitSerifBold.pfb"),
        ),
        (
            "FoxitSerifBoldItalic",
            include_bytes!("../../../../data/standard-fonts/FoxitSerifBoldItalic.pfb"),
        ),
        (
            "FoxitSerifItalic",
            include_bytes!("../../../../data/standard-fonts/FoxitSerifItalic.pfb"),
        ),
        (
            "FoxitSymbol",
            include_bytes!("../../../../data/standard-fonts/FoxitSymbol.pfb"),
        ),
    ];
    let mut plainly = 0usize;
    for (name, data) in faces {
        let glyphs = skrifa::raw::ps::cff::CffFontRef::new_cff(data, 0, None)
            .expect("a shipped face is a CFF program")
            .num_glyphs();
        assert!(glyphs > 1, "{name} holds glyphs");
        for glyph in 0..u16::try_from(glyphs).expect("a CFF holds at most 65 535 glyphs") {
            let (defect, plain) = crate::cff::walked_whole(data, glyph).unwrap_or_else(|| {
                panic!("{name} glyph {glyph} is walked to its end, so the answer covers all of it")
            });
            assert_eq!(
                defect, None,
                "{name} glyph {glyph} reaches a defect: walk it at run time, or draw it otherwise"
            );
            plainly += usize::from(plain);
        }
    }
    // One loop over the bytes answered for some of these as the walk did (ADR 10578): were it to
    // answer for none, the comparison above would be of nothing.
    assert!(
        plainly > 500,
        "{plainly} glyphs were answered for without a walk"
    );
}

#[test]
fn a_shared_clean_subroutine_is_walked_once_and_the_defect_after_it_still_found() {
    // Global subroutine 0, `0 0 rmoveto 10 0 rlineto return`, is a clean leaf; `exclam` calls it
    // and then uses `add`. The first walk fills the font's table, the second answers the call
    // from it, and both find the operator after the call.
    let leaf = vec![139, 139, 21, 149, 139, 5, 11];
    let exclam = [vec![32, 29], ADDED[3..].to_vec()].concat();
    let program = cff(&exclam, &[leaf]);
    let clean = std::sync::Mutex::default();
    for _ in 0..2 {
        assert_eq!(
            crate::cff::upstream_defect(&program, 2, Some(&clean), None),
            Some(Defect::Type2Operator("add"))
        );
    }
    let mut table = clean.lock().expect("not poisoned");
    let (global, _) = table.tables(0);
    assert_eq!(global.first(), Some(&true), "the leaf is noted clean");
}

// ---------------------------------------------------------------------------------------------
// 2345-T09: an operator stated without its operands.
// ---------------------------------------------------------------------------------------------

/// `100 200 rmoveto hmoveto 50 0 rlineto 0 50 rlineto endchar`: Technical Note #5177 section 4.1
/// gives `hmoveto` one operand, and this one has none.
const MOVED_BY_NOTHING: [u8; 12] = [239, 247, 92, 21, 22, 189, 139, 5, 139, 189, 5, 14];

/// The CFF reproducer of `doc/upstream/read-fonts-missing-operands.md`.
#[test]
fn upstream_t09_an_operand_missing_from_the_stack_is_taken_from_an_earlier_operator() {
    let drawn = cff_drawn(&cff(&MOVED_BY_NOTHING, &[]));
    // The second move states no distance. The locked read-fonts moves by the first move's 100, the
    // number its bottom stack slot still holds. When this fails, upstream has made an empty stack
    // an error: retire `Defect::Operands`.
    assert!(
        drawn.contains(&Command::Move(200.0, 200.0)),
        "read-fonts moves by a number the operator does not state (2345-T09): {drawn:?}"
    );
}

#[test]
fn a_type2_operator_without_its_operands_draws_notdef_and_says_so() {
    // Each after `100 200 rmoveto`: `hmoveto` with no operand; `10 rlineto` and `10 20 30 rlineto`,
    // which takes pairs; `hhcurveto` with six operands, where the note gives `{dxa dxb dyb dxc}+`
    // and one more in front; `flex` with one of its thirteen; `10 20 endchar`, whose accented form
    // takes four; `callgsubr` with no subroutine number; `rlinecurve` with nine, where two lines would
    // leave the curve five, and `rrcurveto` with five; and two numbers under the `endchar` nobody wrote,
    // the bytes at their end and at a `return`.
    let moved = [239, 247, 92, 21];
    let cases: [(&str, &[u8]); 11] = [
        ("hmoveto", &[22, 14]),
        ("rlineto", &[149, 5, 14]),
        ("rlineto", &[149, 159, 169, 5, 14]),
        ("hhcurveto", &[149, 149, 149, 149, 149, 149, 27, 14]),
        ("flex", &[149, 12, 35, 14]),
        ("endchar", &[149, 159, 14]),
        ("callgsubr", &[29, 14]),
        (
            "rlinecurve",
            &[149, 149, 149, 149, 149, 149, 149, 149, 149, 25, 14],
        ),
        ("rrcurveto", &[149, 149, 149, 149, 149, 8, 14]),
        ("endchar", &[139, 139]),
        ("endchar", &[139, 139, 11]),
    ];
    for (operator, rest) in cases {
        let font = cff_font(&cff(&[&moved, rest].concat(), &[vec![11]]));
        assert_stood_in(&font, CODE_EXCLAM, Defect::Operands(operator));
    }
}

#[test]
fn a_type2_operator_with_operands_the_note_gives_it_is_drawn() {
    // The widths of section 4.1's Note 4, the odd counts the note's section 4.1 gives the curve
    // operators, and an operand left over beneath a move, which no operator takes from anywhere
    // but the stack.
    let cases: [&[u8]; 10] = [
        // `50 100 200 rmoveto 10 hlineto endchar`.
        &[189, 239, 247, 92, 21, 149, 6, 14],
        // `50 100 hmoveto 10 10 10 10 10 hhcurveto endchar`.
        &[189, 239, 22, 149, 149, 149, 149, 149, 27, 14],
        // `100 hmoveto 10 10 10 10 10 10 10 10 10 hvcurveto endchar`.
        &[239, 22, 149, 149, 149, 149, 149, 149, 149, 149, 149, 31, 14],
        // `100 hmoveto` and `rcurveline` with eight.
        &[239, 22, 149, 149, 149, 149, 149, 149, 149, 149, 24, 14],
        // `100 hmoveto 10 0 callgsubr endchar`, where global subroutine 0 is `10 rlineto`: a
        // subroutine finishes a line whose first operand its caller pushed.
        &[239, 22, 149, 32, 29, 14],
        // `100 hmoveto 1 2 3 hmoveto 10 hlineto endchar`.
        &[239, 22, 140, 141, 142, 22, 149, 6, 14],
        // `100 hmoveto` and `rlinecurve` with ten, and `rrcurveto` with six and one too many.
        &[
            239, 22, 149, 149, 149, 149, 149, 149, 149, 149, 149, 149, 25, 14,
        ],
        &[239, 22, 149, 149, 149, 149, 149, 149, 149, 8, 14],
        // `100 hmoveto 10 hlineto`, and no `endchar`: nothing is held where one is supplied, or one number.
        &[239, 22, 149, 6],
        &[239, 22, 149, 6, 149],
    ];
    for case in cases {
        let font = cff_font(&cff(case, &[vec![149, 5, 11]]));
        assert_eq!(font.outline_refusal(CODE_EXCLAM), None, "{case:?}");
        assert!(font.outline(CODE_EXCLAM).is_some(), "{case:?}");
    }
}

#[test]
fn a_subroutine_clean_on_an_empty_stack_is_walked_again_under_an_operand() {
    // Global subroutine 0 is `10 0 rlineto return`: clean where the caller left nothing on the
    // stack, and an `rlineto` of three operands where the caller left one.
    let subr = vec![149, 139, 5, 11];
    let exclam = [139, 22, 32, 29, 149, 32, 29, 14];
    let program = cff(&exclam, &[subr]);
    let clean = std::sync::Mutex::default();
    for _ in 0..2 {
        assert_eq!(
            crate::cff::upstream_defect(&program, 2, Some(&clean), None),
            Some(Defect::Operands("rlineto"))
        );
    }
}

#[test]
fn a_type1_operator_without_its_operands_draws_notdef_and_says_so() {
    let line = [op(&[100, 200], RMOVETO), op(&[50, 0], RLINETO)].concat();
    let cases: [(&str, Vec<u8>); 5] = [
        ("rmoveto", op(&[100], RMOVETO)),
        ("rlineto", op(&[100], RLINETO)),
        ("div", escaped(&[100], 12)),
        ("setcurrentpoint", escaped(&[100], SETCURRENTPOINT)),
        // The end of a flex no `OtherSubrs` 1 began and no move filled: chapter 8 gives it seven
        // coordinate pairs.
        (
            "callothersubr",
            escaped(&[50, 90, 100, 3, 0], CALLOTHERSUBR),
        ),
    ];
    for (operator, short) in cases {
        let glyph = [
            op(&[0, 600], HSBW),
            line.clone(),
            short,
            vec![CLOSEPATH, ENDCHAR],
        ]
        .concat();
        let (font, _) = type1_font(&glyph, &[], &[]);
        assert_stood_in(&font, CODE_A, Defect::Operands(operator));
    }
}

// ---------------------------------------------------------------------------------------------
// 2345-T05: the two readings ADR 10425 records.
// ---------------------------------------------------------------------------------------------

/// `seac`'s `adx` and `ady` lead from the base's left sidebearing point to the accent's (Adobe
/// Technical Note #5015 section 6, which corrects the Type 1 Font Format's "origin"; ADR 10425).
///
/// `A` is `15 600 hsbw 93 195 40 110 196 seac` over `n`, whose sidebearing is 15 as the accented
/// character's is, and `tilde`, whose own is 93. The accent's sidebearing point is then at
/// (15 + 195, 0 + 40), and its first point `0 100 rmoveto` above that.
#[test]
fn an_accent_is_placed_by_its_sidebearing_point() {
    let square = |sidebearing: i32| {
        [
            op(&[sidebearing, 500], HSBW),
            op(&[0, 100], RMOVETO),
            op(&[50, 0], RLINETO),
            op(&[0, 50], RLINETO),
            vec![CLOSEPATH, ENDCHAR],
        ]
        .concat()
    };
    let a = [
        op(&[15, 600], HSBW),
        escaped(&[93, 195, 40, 110, 196], SEAC),
    ]
    .concat();
    let (font, data) = type1_font(&a, &[("n", square(15)), ("tilde", square(93))], &[]);
    let drawn = type1_drawn(&data, "A").expect("the accented character draws");
    let starts: Vec<Command> = drawn
        .iter()
        .copied()
        .filter(|command| matches!(command, Command::Move(..)))
        .collect();
    assert_eq!(
        starts,
        [Command::Move(15.0, 100.0), Command::Move(210.0, 140.0)],
        "the base where its sidebearing puts it, the accent by the two sidebearing points"
    );
    assert_eq!(font.outline_refusal(CODE_A), None);
}

/// A flex is drawn as its two curves at every size (ADR 10425): the outline is made once, in
/// character space, and is the same whatever the control height in front of it says.
#[test]
fn a_flex_is_drawn_as_its_two_curves() {
    // `tilde`'s flex is ten units high under a control height of 50 hundredths of a pixel.
    let (font, data) = type1_font(&flexed_tilde(), &[], &[]);
    let drawn = type1_drawn(&data, "A").expect("the glyph draws");
    let curves = drawn
        .iter()
        .filter(|command| matches!(command, Command::Curve(..)))
        .count();
    assert_eq!(
        curves, 2,
        "both curves, and no line in their place: {drawn:?}"
    );
    assert_eq!(font.outline_refusal(CODE_A), None);
}

#[path = "../../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

/// Review 2492's U01: glyph `A` as `0 0 0 65 65 seac`, whose base and accent are both
/// `StandardEncoding`'s 65, `A` itself. The Type 1 Font Format's `seac` composes two characters into
/// an accented one, and a component that is itself accented is outside it; the walk stops at the
/// nested `seac`, as `read-fonts`' evaluator does, rather than following `A` into `A` until the
/// stack is gone. Run on a 256 KiB stack in a child of its own (review 2498's harness C8), so the
/// overflow it guards against fails this test alone.
#[test]
fn a_seac_whose_components_are_itself_is_refused_not_followed() {
    let bounds =
        hostile_shapes::Bounds::new(Duration::from_secs(10), usize::MAX).with_stack(256 << 10);
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let (font, data) = type1_font(&escaped(&[0, 0, 0, 65, 65], SEAC), &[], &[]);
        let (program, glyph) = type1_glyph(&data, "A");
        assert_eq!(program.upstream_defect(&data, glyph), None);
        let refusal = font.outline_refusal(CODE_A);
        assert!(refusal.is_some(), "the glyph is refused, by name");
    });
    outcome.assert_within_bounds();
}
