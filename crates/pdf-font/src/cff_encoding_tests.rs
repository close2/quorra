//! A program's own encoding read in one pass, held to the dependency's answer for each code
//! (Adobe Technical Note #5176, section 12; ADR 10578).

use skrifa::raw::ps::cff::encoding::Encoding;

use super::{StatedEncoding, codes_of, int5, open, push_index, push_operator, stated_encoding};

/// A shipped face whose charset is its own, which the supplements below name glyphs of.
const FACE: &[u8] = include_bytes!("../../../data/standard-fonts/FoxitSerif.pfb");

/// Holds [`codes_of`] to `Encoding::map` over `table`, an encoding's bytes from its format byte
/// on. `None` where the bytes are no encoding.
fn agrees(table: &[u8]) -> Option<usize> {
    // Offsets 0 and 1 name the predefined encodings.
    let data = [&[0, 0], table].concat();
    let encoding = Encoding::new(&data, 2)?;
    let font = open(FACE).expect("a shipped face opens");
    let charset = font.charset().expect("a shipped face has a charset");
    let StatedEncoding::Custom(custom) = &encoding else {
        panic!("offset 2 is no predefined encoding");
    };
    let codes = codes_of(custom, &charset);
    let mut selected = 0usize;
    for (code, slot) in (0u8..=255).zip(codes.iter()) {
        // A glyph past what 16 bits number is none: a CFF holds at most 65 535.
        let asked = encoding
            .map(&charset, code)
            .and_then(|glyph| u16::try_from(glyph.to_u32()).ok());
        assert_eq!(*slot, asked, "code {code} of the encoding {table:?}");
        selected = selected.saturating_add(usize::from(slot.is_some()));
    }
    Some(selected)
}

#[test]
fn a_programs_encoding_gives_each_code_the_glyph_the_dependency_does() {
    // Format 0: codes 65, 66 and 65 again, which keeps its first glyph.
    assert_eq!(agrees(&[0, 3, 65, 66, 65]), Some(2));
    // Format 1: 65 to 69, then 67 to 68 over it, then 250 with ten more, past code 255.
    assert_eq!(agrees(&[1, 3, 65, 4, 67, 1, 250, 10]), Some(11));
    // Format 1 with a range after one that ran past code 255: its glyphs are numbered on.
    assert_eq!(agrees(&[1, 2, 250, 10, 65, 0]), Some(7));
    // Supplements: 65 given `B` (identifier 35) and then `C`; 66 an identifier the charset does not
    // hold, which leaves it to the table; 90 `A`.
    let supplemented = [
        0x80, 2, 65, 66, 4, 65, 0, 35, 65, 0, 36, 66, 0xff, 0xff, 90, 0, 34,
    ];
    assert_eq!(agrees(&supplemented), Some(3));
    // No codes, and no encoding.
    assert_eq!(agrees(&[0, 0]), Some(0));
    assert_eq!(agrees(&[2, 0]), None);
    assert_eq!(agrees(&[0, 3, 65]), None);
}

#[test]
fn an_encoding_of_any_bytes_gives_each_code_the_glyph_the_dependency_does() {
    let mut state = 0x3407_u64;
    let mut byte = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()[3]
    };
    let mut read = 0usize;
    for round in 0u8..200 {
        let format = [0, 1, 0x80, 0x81][usize::from(round % 4)];
        let mut table = vec![format, byte()];
        table.extend((0..1_400).map(|_| byte()));
        read = read.saturating_add(usize::from(agrees(&table).is_some()));
    }
    assert_eq!(read, 200, "every table is long enough for what it states");
}

/// A bare program of `.notdef`, `A`, `B` and `C`, its Top DICT stating an `Encoding` at each of
/// `tables` in turn, format 0 tables of their codes.
fn stating(tables: &[&[u8]]) -> Vec<u8> {
    let head = |charset: usize, encodings: &[usize], charstrings: usize| {
        let mut top = Vec::new();
        for (at, operator) in std::iter::once((charset, 15))
            .chain(encodings.iter().map(|&at| (at, 16)))
            .chain([(charstrings, 17)])
        {
            top.extend(int5(i64::try_from(at).expect("a small program")));
            push_operator(&mut top, operator);
        }
        let mut out = vec![1, 0, 4, 4];
        push_index(&mut out, &[b"F".to_vec()]);
        push_index(&mut out, &[top]);
        push_index(&mut out, &[]);
        push_index(&mut out, &[]);
        out
    };
    // Each offset takes five bytes whatever it is, so the head is as long with the true ones.
    let charset = head(0, &vec![0; tables.len()], 0).len();
    // Table 1 of the note numbers `A`, `B` and `C` 34 to 36.
    let mut body = vec![0, 0, 34, 0, 35, 0, 36];
    let mut encodings = Vec::new();
    for table in tables {
        encodings.push(charset.strict_add(body.len()));
        body.extend([0, u8::try_from(table.len()).expect("a few codes")]);
        body.extend_from_slice(table);
    }
    let charstrings = charset.strict_add(body.len());
    push_index(&mut body, &vec![vec![14]; 4]);
    let mut out = head(charset, &encodings, charstrings);
    out.extend(body);
    out
}

/// A program's own encoding is found through its Top DICT and read in one pass, with the
/// dependency's answer for each code; of two entries the last stands (Technical Note #5176,
/// section 4 has each operator once, and a later one replaces what an earlier set).
#[test]
fn a_programs_own_encoding_is_read_in_one_pass() {
    let last: &[u8] = &[97, 98, 99];
    for tables in [&[last][..], &[&[65, 66, 67], last]] {
        let program = stating(tables);
        let font = open(&program).expect("the program opens");
        let charset = font.charset().expect("it has a charset");
        let stated = stated_encoding(&program).expect("it states an encoding of its own");
        let codes = codes_of(&stated, &charset);
        let asked = font.encoding().expect("the dependency reads it");
        for (code, slot) in (0u8..=255).zip(codes.iter()) {
            let glyph = asked
                .map(code)
                .and_then(|glyph| u16::try_from(glyph.to_u32()).ok());
            assert_eq!(*slot, glyph, "code {code} of {tables:?}");
        }
        assert_eq!(codes[97..100], [Some(1), Some(2), Some(3)], "{tables:?}");
        assert_eq!(codes[65], None, "{tables:?}");
    }
}

/// Technical Note #5176's Table 9 has a program that states no `Encoding` use the predefined one,
/// which the dependency answers.
#[test]
fn a_predefined_encoding_is_not_read_as_a_programs_own() {
    let predefined = open(FACE)
        .expect("a shipped face opens")
        .encoding()
        .is_some_and(|encoding| encoding.predefined().is_some());
    assert!(predefined, "the face states no encoding of its own");
    assert!(stated_encoding(FACE).is_none());
}
