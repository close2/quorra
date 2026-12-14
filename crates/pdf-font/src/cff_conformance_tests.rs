//! Technical Note #5176's structure, held one rule at a time: a program built to the note
//! conforms, and the same program with one defect departs exactly there.

use std::collections::HashMap;

use super::super::int5;
use super::super::width_tests::{OMITTED, cid_keyed_two_font_dicts, name_keyed_with};
use super::{
    Dict, DictKind, Entry, Fault, Judged, OP_CHARSET, OP_ENCODING, Operand, Program, Structure,
    charset, dict, encoding, fd_select, index, judge,
};

fn faults(program: &[u8]) -> Vec<Fault> {
    judge(program)
        .departures
        .into_iter()
        .map(|departure| departure.fault)
        .collect()
}

/// A name-keyed program with the given Private DICT bytes and two empty glyphs.
fn with_private(private: &[u8]) -> Vec<Fault> {
    faults(&name_keyed_with(&[OMITTED, OMITTED], private))
}

/// Where `needle` first occurs in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .expect("the fixture holds the bytes")
}

/// The CID-keyed fixture's charset (format 2, CIDs 1 to 3) and `FDSelect` (format 0), adjacent.
const CHARSET_THEN_FD_SELECT: [u8; 10] = [2, 0, 1, 0, 2, 0, 0, 0, 1, 1];

/// A Top DICT of one `Encoding` or `charset` entry stating `at`.
fn top_stating(operator: u16, at: i64) -> Dict {
    Dict {
        kind: DictKind::Top,
        entries: vec![Entry {
            operator,
            operands: vec![Operand::Integer(at)],
            at: 0,
        }],
    }
}

#[test]
fn a_program_built_to_the_note_conforms() {
    assert_eq!(with_private(&[]), []);
    let mut private = int5(100).to_vec();
    private.extend_from_slice(&[20, 139, 139, 6, 139, 139, 7]);
    assert_eq!(with_private(&private), [], "BlueValues before OtherBlues");
    assert_eq!(faults(&cid_keyed_two_font_dicts(&[], &[])), []);
}

/// A real program: the `CFF ` table of the OpenType fixture `pdf-model`'s selection tests use,
/// written by a font tool and not by this crate.
#[test]
fn a_font_tools_program_conforms() {
    let otf = include_bytes!("../../pdf-model/tests/fixtures/opentype-selection/cff.otf");
    let font = skrifa::FontRef::new(otf).expect("the fixture is an OpenType font");
    let cff = font
        .table_data(skrifa::raw::types::Tag::new(b"CFF "))
        .expect("it carries a CFF table");
    let judged = judge(cff.as_bytes());
    assert!(judged.conforms(), "{:?}", judged.departures);
}

#[test]
fn the_header_is_held_to_section_6() {
    let mut program = name_keyed_with(&[OMITTED], &[]);
    program[0] = 2;
    assert_eq!(faults(&program), [Fault::MajorVersion(2)]);
    let mut program = name_keyed_with(&[OMITTED], &[]);
    program[2] = 3;
    assert_eq!(faults(&program), [Fault::HeaderSize(3)]);
    let mut program = name_keyed_with(&[OMITTED], &[]);
    program[3] = 0;
    assert_eq!(faults(&program), [Fault::OffSize(Structure::Header, 0)]);
    assert_eq!(faults(&[1, 0]), [Fault::Outside(Structure::Header)]);
}

#[test]
fn an_index_is_held_to_section_5() {
    let mut judged = Judged::default();
    assert!(index(&[0, 1, 5, 1, 2], 0, Structure::StringIndex, &mut judged).is_none());
    assert_eq!(
        judged.departures[0].fault,
        Fault::OffSize(Structure::StringIndex, 5)
    );

    let mut judged = Judged::default();
    let read = index(
        &[0, 1, 1, 2, 3, b'a', b'b'],
        0,
        Structure::StringIndex,
        &mut judged,
    );
    assert!(read.is_some());
    assert_eq!(
        judged.departures[0].fault,
        Fault::FirstOffset(Structure::StringIndex, 2)
    );

    let mut judged = Judged::default();
    let read = index(
        &[0, 2, 1, 1, 3, 2, b'a', b'b'],
        0,
        Structure::StringIndex,
        &mut judged,
    );
    assert!(read.is_none());
    assert_eq!(
        judged.departures[0].fault,
        Fault::OffsetsDecrease(Structure::StringIndex, 2)
    );

    let mut judged = Judged::default();
    assert!(
        index(
            &[0, 1, 1, 1, 9, b'a'],
            0,
            Structure::StringIndex,
            &mut judged
        )
        .is_none()
    );
    assert_eq!(
        judged.departures[0].fault,
        Fault::Outside(Structure::StringIndex)
    );
}

/// ISO 32000-2 §9.9: an embedded CFF holds one font; section 8: one Top DICT per name.
#[test]
fn a_set_of_fonts_is_not_one_font() {
    let program = name_keyed_with(&[OMITTED], &[]);
    // The Name INDEX is `0 1 1 1 2 F` at byte 4; restate it as two names over the same bytes,
    // `0 2 1 1 1 2`, whose second name is empty and whose data is the byte `F`.
    let mut two = program.clone();
    two.splice(4..10, [0, 2, 1, 1, 1, 2, b'F']);
    let found = faults(&two);
    assert!(found.contains(&Fault::NotOneFont(2)), "{found:?}");
    assert!(
        found.contains(&Fault::TopDictsPerName { names: 2, dicts: 1 }),
        "{found:?}"
    );
}

#[test]
fn a_dict_is_held_to_section_4_and_appendix_h() {
    assert_eq!(
        with_private(&[22]),
        [Fault::ReservedByte(DictKind::Private, 22)]
    );
    assert_eq!(
        with_private(&[139, 12, 15]),
        [Fault::ReservedOperator(DictKind::Private, 0x0c0f)]
    );
    assert_eq!(
        with_private(&[139]),
        [Fault::OperandsWithoutOperator(DictKind::Private)]
    );
    let mut crowded = vec![139; 49];
    crowded.push(6);
    assert_eq!(
        with_private(&crowded),
        [Fault::TooManyOperands(DictKind::Private)]
    );
    // `1d` is the digit 1 and the reserved nibble; `ff` ends the number.
    assert_eq!(
        with_private(&[30, 0x1d, 0xff, 10]),
        [Fault::ReservedNibble(DictKind::Private)]
    );
    assert_eq!(
        with_private(&[30, 0x12]),
        [Fault::UnendedReal(DictKind::Private)]
    );
    assert_eq!(
        with_private(&[30, 0xf1, 10]),
        [Fault::UnendedReal(DictKind::Private)],
        "an end nibble in the high half is padded by a second"
    );
}

#[test]
fn each_operator_is_held_to_its_table_and_its_operands_to_table_6() {
    assert_eq!(
        with_private(&[139, 15]),
        [Fault::OutOfPlace(DictKind::Private, 15)],
        "charset is a Top DICT operator"
    );
    assert_eq!(
        with_private(&[139, 139, 10]),
        [Fault::OperandCount {
            dict: DictKind::Private,
            operator: 10,
            found: 2
        }]
    );
    assert_eq!(
        with_private(&[6]),
        [Fault::OperandCount {
            dict: DictKind::Private,
            operator: 6,
            found: 0
        }],
        "a delta is one or more numbers"
    );
    assert_eq!(
        with_private(&[141, 12, 14]),
        [Fault::OperandKind(DictKind::Private, 0x0c0e)],
        "ForceBold is a boolean"
    );
    let mut subrs = int5(1_000_000).to_vec();
    subrs.push(19);
    assert_eq!(
        with_private(&subrs),
        [Fault::Outside(Structure::LocalSubrIndex)]
    );
}

#[test]
fn the_other_blues_follow_the_blues_they_extend() {
    assert_eq!(
        with_private(&[139, 139, 7, 139, 139, 6]),
        [Fault::BluesOrder(7)]
    );
}

#[test]
fn a_font_holds_glyph_0_and_no_more_glyphs_than_its_charset_names() {
    assert_eq!(faults(&name_keyed_with(&[], &[])), [Fault::NoGlyphs]);
    let glyphs = vec![OMITTED; 230];
    assert_eq!(
        faults(&name_keyed_with(&glyphs, &[])),
        [Fault::PredefinedCharsetShort { id: 0, glyphs: 230 }]
    );
}

#[test]
fn a_cid_keyed_font_is_held_to_section_18() {
    let program = cid_keyed_two_font_dicts(&[], &[]);
    let charset_at = find(&program, &CHARSET_THEN_FD_SELECT);

    let mut predefined = program.clone();
    let mut stated = int5(i64::try_from(charset_at).expect("a small offset")).to_vec();
    stated.push(15);
    let entry = find(&predefined, &stated);
    predefined.splice(entry..entry + 5, int5(0));
    assert!(faults(&predefined).contains(&Fault::PredefinedCharsetInCidFont(0)));

    let mut unselected = program.clone();
    let entry = find(&unselected, &[12, 37]);
    unselected[entry + 1] = 38;
    assert!(faults(&unselected).contains(&Fault::Missing(DictKind::Top, 0x0c25)));

    let mut repeated = program.clone();
    repeated[charset_at + 2] = 0;
    assert_eq!(
        faults(&repeated),
        [Fault::RepeatedName(0)],
        "CID 0 is glyph 0's"
    );

    let mut past = program.clone();
    past[charset_at + 9] = 2;
    assert_eq!(faults(&past), [Fault::FontDictIndex { glyph: 3, index: 2 }]);

    let mut format = program;
    format[charset_at + 5] = 5;
    assert_eq!(faults(&format), [Fault::Format(Structure::FdSelect, 5)]);
}

#[test]
fn a_format_3_fd_select_is_held_to_section_19() {
    let run = |bytes: &[u8]| {
        let mut judged = Judged::default();
        fd_select(bytes, 0, 4, 2, &mut judged);
        judged
            .departures
            .into_iter()
            .map(|departure| departure.fault)
            .collect::<Vec<_>>()
    };
    assert_eq!(run(&[3, 0, 2, 0, 0, 0, 0, 2, 1, 0, 4]), []);
    assert_eq!(
        run(&[3, 0, 2, 0, 1, 0, 0, 2, 1, 0, 4]),
        [Fault::FirstRangeNotGlyphZero]
    );
    assert_eq!(
        run(&[3, 0, 2, 0, 0, 0, 0, 0, 1, 0, 4]),
        [Fault::RangesNotIncreasing(0)]
    );
    assert_eq!(
        run(&[3, 0, 1, 0, 0, 0, 0, 3]),
        [Fault::Sentinel {
            found: 3,
            glyphs: 4
        }]
    );
    assert_eq!(
        run(&[3, 0, 1, 0, 0, 7, 0, 4]),
        [Fault::FontDictIndex { glyph: 0, index: 7 }]
    );
}

fn program(data: &[u8]) -> Program<'_> {
    Program {
        data,
        strings: Some(0),
    }
}

fn charset_faults(data: &[u8], cid_keyed: bool, glyphs: usize) -> Vec<Fault> {
    let mut judged = Judged::default();
    charset(
        &program(data),
        &top_stating(OP_CHARSET, 3),
        cid_keyed,
        glyphs,
        &mut judged,
    );
    judged.departures.into_iter().map(|d| d.fault).collect()
}

#[test]
fn a_charset_is_held_to_section_13() {
    let padding = [0u8; 3];
    let with = |bytes: &[u8]| [&padding[..], bytes].concat();
    assert_eq!(charset_faults(&with(&[0, 0, 1, 0, 2]), false, 3), []);
    assert_eq!(
        charset_faults(&with(&[0, 0, 1, 0, 1]), false, 3),
        [Fault::RepeatedName(1)]
    );
    assert_eq!(
        charset_faults(&with(&[0, 1, 144]), false, 2),
        [Fault::UnresolvedSid(400)],
        "past the standard strings, and the String INDEX is empty"
    );
    assert_eq!(
        charset_faults(&with(&[0, 1, 144]), true, 2),
        [],
        "a CID is not a SID"
    );
    assert_eq!(
        charset_faults(&with(&[3]), false, 2),
        [Fault::Format(Structure::Charset, 3)]
    );
    assert_eq!(
        charset_faults(&with(&[1, 0, 1]), false, 3),
        [Fault::Outside(Structure::Charset)]
    );
}

fn encoding_faults(data: &[u8], glyphs: usize, names: Option<&HashMap<u16, usize>>) -> Vec<Fault> {
    let mut judged = Judged::default();
    encoding(
        &program(data),
        &top_stating(OP_ENCODING, 2),
        glyphs,
        names,
        &mut judged,
    );
    judged.departures.into_iter().map(|d| d.fault).collect()
}

#[test]
fn an_encoding_is_held_to_section_12() {
    let with = |bytes: &[u8]| [&[0u8, 0][..], bytes].concat();
    assert_eq!(encoding_faults(&with(&[0, 2, 65, 66]), 3, None), []);
    assert_eq!(
        encoding_faults(&with(&[0, 3, 65, 66, 67]), 3, None),
        [Fault::MoreCodesThanGlyphs {
            encoded: 3,
            glyphs: 2
        }]
    );
    assert_eq!(
        encoding_faults(&with(&[1, 1, 255, 1]), 3, None),
        [Fault::CodePast255(256)]
    );
    assert_eq!(
        encoding_faults(&with(&[2]), 3, None),
        [Fault::Format(Structure::FontEncoding, 2)]
    );
    let names = HashMap::from([(34u16, 1usize), (35, 2)]);
    assert_eq!(
        encoding_faults(&with(&[0x80, 1, 65, 1, 97, 0, 34]), 3, Some(&names)),
        [],
        "a second code for glyph 1, which code 65 encodes"
    );
    assert_eq!(
        encoding_faults(&with(&[0x80, 1, 65, 1, 98, 0, 35]), 3, Some(&names)),
        [Fault::SupplementUnencoded(35)],
        "glyph 2 is not in the main table"
    );
}

#[test]
fn a_dict_reads_to_its_entries() {
    let mut judged = Judged::default();
    let read = dict(&[139, 10, 239, 11], 0..4, DictKind::Private, &mut judged);
    assert!(judged.conforms());
    assert_eq!(
        read.entries
            .iter()
            .map(|entry| entry.operator)
            .collect::<Vec<_>>(),
        [10, 11]
    );
}

#[test]
fn departures_past_the_bound_are_counted() {
    let mut judged = Judged::default();
    let bytes: Vec<u8> = std::iter::repeat_n(22, 100).collect();
    dict(&bytes, 0..100, DictKind::Top, &mut judged);
    assert_eq!(judged.departures.len(), super::MOST_DEPARTURES);
    assert_eq!(judged.count(), 100);
}
