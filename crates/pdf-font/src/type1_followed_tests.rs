//! A Type 1 program restated to follow Adobe Type 1 Font Format where the restatement changes
//! nothing a reader draws, and refused by its departure everywhere else (ADR 7325).

use super::conformance::{Dictionary, Fault, Portions, judge};
use super::tests::{ENDCHAR, HSBW, number, plain_glyph};
use super::{NotFollowed, Program, with_format_followed};

/// Section 7.1's encryption from `key`, with its constants 52845 and 22719.
fn encrypt(plain: &[u8], mut r: u16) -> Vec<u8> {
    plain
        .iter()
        .map(|&byte| {
            let cipher = byte ^ r.to_be_bytes()[0];
            r = u16::from(cipher)
                .wrapping_add(r)
                .wrapping_mul(52845)
                .wrapping_add(22719);
            cipher
        })
        .collect()
}

/// `/name count RD bytes ND`, the charstring encrypted under section 7.3's key after four bytes.
fn glyph(name: &str, body: &[u8]) -> Vec<u8> {
    let bytes = encrypt(&[&[0u8; 4][..], body].concat(), 4330);
    let mut out = format!("/{name} {} RD ", bytes.len()).into_bytes();
    out.extend_from_slice(&bytes);
    out.extend_from_slice(b" ND\n");
    out
}

/// `A`: a rectangle 300 by 700 on an advance of 500 (sections 6.4 and 6.5).
fn rectangle() -> Vec<u8> {
    let mut body = number(0);
    body.extend(number(500));
    body.push(HSBW);
    for (dx, dy, command) in [(100, 0, 21), (300, 0, 5), (0, 700, 5), (-300, 0, 5)] {
        body.extend(number(dx));
        body.extend(number(dy));
        body.push(command);
    }
    body.extend([9, ENDCHAR]);
    body
}

/// The clear text section 2.3's example lays out.
const CLEAR: &[u8] = b"%!FontType1-1.1: Test 001.000\n\
    11 dict begin\n\
    /FontInfo 2 dict dup begin\n\
    /version (001.000) readonly def\n\
    /ItalicAngle 0 def\n\
    end readonly def\n\
    /FontName /Test def\n\
    /PaintType 0 def\n\
    /FontType 1 def\n\
    /FontMatrix [0.001 0 0 0.001 0 0] readonly def\n\
    /Encoding 256 array\n\
    0 1 255 {1 index exch /.notdef put} for\n\
    dup 65 /A put\n\
    readonly def\n\
    /FontBBox {0 0 500 700} readonly def\n\
    currentdict end\n\
    currentfile eexec\n";

/// The Private dictionary's entries a conforming program states.
const PRIVATE: &str = "/BlueValues [-10 0 500 510] def\n/MinFeature {16 16} def\n\
    /password 5839 def\n";

/// The fixed-content portion section 2.3 gives.
fn zeros() -> Vec<u8> {
    [
        b"0000000000000000000000000000000000000000000000000000000000000000\n".repeat(8),
        b"cleartomark\n".to_vec(),
    ]
    .concat()
}

/// A program whose Private dictionary states `private`, then its encrypted portion's binary,
/// followed by `fixed`, and the three portions.
fn program(private: &str, fixed: &[u8]) -> (Vec<u8>, Portions) {
    let plain = [
        &b"\xa5\x5a\x00\xff"[..],
        b"dup /Private 8 dict dup begin\n\
          /RD{string currentfile exch readstring pop}executeonly def\n\
          /ND{noaccess def}executeonly def\n\
          /NP{noaccess put}executeonly def\n",
        private.as_bytes(),
        b"/Subrs 0 array\nND\n2 index /CharStrings 2 dict dup begin\n",
        &glyph(".notdef", &plain_glyph(250)),
        &glyph("A", &rectangle()),
        b"end\nend\nreadonly put\nnoaccess put\n\
          dup /FontName get exch definefont pop\nmark currentfile closefile\n",
    ]
    .concat();
    let cipher = encrypt(&plain, 55665);
    let portions = Portions {
        clear: CLEAR.len(),
        encrypted: cipher.len(),
        fixed_included: !fixed.is_empty(),
    };
    ([CLEAR, &cipher, fixed].concat(), portions)
}

/// The decrypted text of a restated program's encrypted portion, its four random bytes dropped.
fn decrypted(program: &[u8], lengths: [usize; 3]) -> Vec<u8> {
    let cipher = &program[lengths[0]..lengths[0].saturating_add(lengths[1])];
    let mut r: u16 = 55665;
    let plain: Vec<u8> = cipher
        .iter()
        .map(|&byte| {
            let plain = byte ^ r.to_be_bytes()[0];
            r = u16::from(byte)
                .wrapping_add(r)
                .wrapping_mul(52845)
                .wrapping_add(22719);
            plain
        })
        .collect();
    plain[4..].to_vec()
}

fn holds(text: &[u8], needle: &str) -> bool {
    text.windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

#[test]
fn a_program_that_follows_the_format_is_not_restated() {
    let (data, portions) = program(PRIVATE, &zeros());
    assert!(judge(&data, portions).conforms());
    assert_eq!(with_format_followed(&data, portions), Ok(None));
}

/// Section 5.3: a font wanting no alignment zones states `BlueValues` as the empty array; section
/// 5.13 gives `MinFeature` and `password` their one value each.
#[test]
fn the_private_entries_the_format_gives_a_value_are_written_with_it() {
    let (data, portions) = program("", &zeros());
    let faults: Vec<Fault> = judge(&data, portions)
        .departures
        .into_iter()
        .map(|departure| departure.fault)
        .collect();
    for key in ["BlueValues", "MinFeature", "password"] {
        assert!(
            faults.contains(&Fault::Missing(Dictionary::Private, key)),
            "{key}"
        );
    }
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    let [clear, encrypted, fixed] = restated.lengths;
    assert_eq!((clear, fixed), (CLEAR.len(), zeros().len()));
    let written = Portions {
        clear,
        encrypted,
        fixed_included: true,
    };
    assert!(judge(&restated.program, written).conforms());
    let text = decrypted(&restated.program, restated.lengths);
    assert!(holds(
        &text,
        "/Private 11 dict dup begin\n/BlueValues [ ] def"
    ));
    assert!(holds(&text, "/MinFeature {16 16} def\n/password 5839 def"));
    // Every glyph draws as it did: the name, the advance and the outline.
    let (before, after) = (
        Program::parse(&data).expect("reads"),
        Program::parse(&restated.program).expect("reads"),
    );
    assert_eq!(before.glyph_names(), after.glyph_names());
    assert_eq!(after.advance(1), Ok(Some(500.0)));
}

/// Section 2.3's fixed-content portion is the specification's, after the `closefile` that ends
/// the encrypted text; bytes standing where it should are written as it.
#[test]
fn a_fixed_content_portion_of_other_bytes_is_written_as_the_format_gives_it() {
    let (data, portions) = program(PRIVATE, &[0x9a_u8; 532]);
    assert!(matches!(
        judge(&data, portions).departures.first().map(|d| &d.fault),
        Some(Fault::FewZeros(0))
    ));
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    assert_eq!(restated.lengths[2], 532);
    assert!(restated.program.ends_with(&zeros()));
    // The encrypted portion is not re-encrypted where nothing in it changes.
    assert_eq!(
        &restated.program[..restated.lengths[0].saturating_add(restated.lengths[1])],
        &data[..portions.clear.saturating_add(portions.encrypted)]
    );
}

/// Section 5.6's restriction: a `BlueScale` past it is a value the producer chose, and no
/// restatement here chooses another.
#[test]
fn a_departure_stating_a_value_of_the_producers_is_refused_by_name() {
    let private = "/BlueValues [-10 0 500 600] def\n/BlueScale 0.5 def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Departs(departure)) => {
            assert_eq!(departure.fault, Fault::BlueScaleTooLarge { height: 100 });
        }
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// A restatable departure beside one that is not: the program is refused, by the one that is not.
#[test]
fn a_program_with_one_departure_not_restated_is_refused_whole() {
    let private = "/BlueShift 5.1 def\n/MinFeature {16 16} def\n/password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Departs(departure)) => assert!(
            matches!(
                departure.fault,
                Fault::EntryKind {
                    key: "BlueShift",
                    ..
                }
            ),
            "{departure}"
        ),
        other => panic!("expected a refusal, found {other:?}"),
    }
}
