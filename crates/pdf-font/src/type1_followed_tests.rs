//! A Type 1 program restated to follow Adobe Type 1 Font Format where the restatement changes
//! nothing a reader draws, and refused by its departure everywhere else (ADR 7325).

use super::conformance::charstrings::{self, Fault as RunFault};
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
    program_drawing(private, fixed, &rectangle())
}

/// [`program`] with `a` as glyph `A`'s charstring.
fn program_drawing(private: &str, fixed: &[u8], a: &[u8]) -> (Vec<u8>, Portions) {
    program_calling(private, fixed, &[], a)
}

/// [`program_drawing`] with `subrs` as its `Subrs` entries, from 0 (section 2.4's
/// `dup <index> <n> RD <bytes> NP`, each encrypted as a charstring is).
fn program_calling(private: &str, fixed: &[u8], subrs: &[&[u8]], a: &[u8]) -> (Vec<u8>, Portions) {
    let mut entries = format!("/Subrs {} array\n", subrs.len()).into_bytes();
    for (index, body) in subrs.iter().enumerate() {
        let bytes = encrypt(&[&[0u8; 4][..], body].concat(), 4330);
        entries.extend(format!("dup {index} {} RD ", bytes.len()).into_bytes());
        entries.extend_from_slice(&bytes);
        entries.extend_from_slice(b" NP\n");
    }
    entries.extend_from_slice(b"ND\n");
    let plain = [
        &b"\xa5\x5a\x00\xff"[..],
        b"dup /Private 8 dict dup begin\n\
          /RD{string currentfile exch readstring pop}executeonly def\n\
          /ND{noaccess def}executeonly def\n\
          /NP{noaccess put}executeonly def\n",
        private.as_bytes(),
        &entries,
        b"2 index /CharStrings 2 dict dup begin\n",
        &glyph(".notdef", &plain_glyph(250)),
        &glyph("A", a),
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

/// Section 5.8's note: zones closer than `BlueFuzz` allows are edges the producer chose, and no
/// restatement here chooses others.
#[test]
fn a_departure_stating_a_value_of_the_producers_is_refused_by_name() {
    let private = "/BlueValues [-10 0 500 510] def\n/OtherBlues [-200 -190 -14 -12] def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Departs(departure)) => assert!(
            matches!(departure.fault, Fault::ZonesTooClose { .. }),
            "{departure}"
        ),
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// The restated program of `private`, judged to follow the format and drawing every glyph as the
/// source did, with its decrypted text.
fn blue_scale_restated(private: &str, a: &[u8]) -> (super::FormatFollowed, Vec<u8>) {
    let (data, portions) = program_drawing(private, &zeros(), a);
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    let [clear, encrypted, _] = restated.lengths;
    let written = Portions {
        clear,
        encrypted,
        fixed_included: true,
    };
    assert!(judge(&restated.program, written).conforms());
    let (before, after) = (
        Program::parse(&data).expect("reads"),
        Program::parse(&restated.program).expect("reads"),
    );
    assert_eq!(before.glyph_names(), after.glyph_names());
    assert_eq!(after.advance(1), Ok(Some(500.0)));
    let text = decrypted(&restated.program, restated.lengths);
    (restated, text)
}

/// Section 5.6: `BlueScale` times the tallest zone below 1. A stated value past it is written as
/// the largest six-place decimal within it, and the result says so (ADR 8805): 9 999 millionths
/// times a zone of 100 is 0.9999, and 10 000 would be 1.
#[test]
fn a_blue_scale_past_its_restriction_is_written_within_it() {
    let private = "/BlueValues [-10 0 500 600] def\n/BlueScale 0.5 def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    assert!(matches!(
        judge(&data, portions).departures.first().map(|d| &d.fault),
        Some(Fault::BlueScaleTooLarge { height: 100 })
    ));
    let (restated, text) = blue_scale_restated(private, &rectangle());
    assert!(restated.blue_scale_restated);
    assert!(
        holds(&text, "/BlueScale 0.009999 def"),
        "{}",
        String::from_utf8_lossy(&text)
    );
    assert!(!holds(&text, "/BlueScale 0.5"));
    // The dictionary's size is not raised where no entry is added.
    assert!(holds(&text, "/Private 8 dict dup begin"));
}

/// Section 5.6's default, 0.039625, stands where the dictionary states no `BlueScale`; past the
/// restriction, the entry is added with a value within it (ADR 8805): 33 333 millionths times a
/// zone of 30 is 0.99999.
#[test]
fn a_default_blue_scale_past_its_restriction_is_stated_within_it() {
    let private = "/BlueValues [-30 0 500 510] def\n/MinFeature {16 16} def\n\
        /password 5839 def\n";
    let (restated, text) = blue_scale_restated(private, &rectangle());
    assert!(restated.blue_scale_restated);
    assert!(holds(
        &text,
        "/Private 9 dict dup begin\n/BlueScale 0.033333 def"
    ));
}

/// Section 5.6's restriction is judged over zones of integers, so a `BlueScale` past it behind
/// blues written as reals comes into view only once they are written as integers; the second pass
/// restates it.
#[test]
fn a_blue_scale_behind_blues_written_as_reals_is_written_within_it() {
    let private = "/BlueValues [-10.000 0.000 500.000 600.000] def\n/BlueScale 0.5 def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    assert!(
        !judge(&data, portions)
            .departures
            .iter()
            .any(|departure| matches!(departure.fault, Fault::BlueScaleTooLarge { .. }))
    );
    let (restated, text) = blue_scale_restated(private, &rectangle());
    assert!(restated.blue_scale_restated);
    assert!(holds(&text, "/BlueValues [ -10 0 500 600 ] def"));
    assert!(holds(&text, "/BlueScale 0.009999 def"));
}

/// A restatement of the charstrings after the `BlueScale` keeps saying the `BlueScale` was
/// restated, so that the caller names the loss whatever else was written.
#[test]
fn a_blue_scale_restated_beside_a_charstring_restatement_is_still_said() {
    let private = "/BlueValues [-10 0 500 600] def\n/BlueScale 0.5 def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let (restated, text) = blue_scale_restated(private, &hinted(&[], &[139, 139]));
    assert_eq!(restated.hints.trailing, 1);
    assert!(restated.blue_scale_restated);
    assert!(holds(&text, "/BlueScale 0.009999 def"));
    assert!(runs_whole(&restated).conforms());
}

/// A program restated for another reason, with a `BlueScale` within section 5.6's restriction,
/// does not say the `BlueScale` was restated.
#[test]
fn a_blue_scale_within_its_restriction_is_not_said_restated() {
    let (data, portions) = program(
        "/BlueScale 0.009 def\n/BlueValues [-10 0 500 600] def\n",
        &zeros(),
    );
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    assert!(!restated.blue_scale_restated);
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

/// [`rectangle`] with `hints` run after its `hsbw` and `after` after its `endchar`.
fn hinted(hints: &[(&[i32], &[u8])], after: &[u8]) -> Vec<u8> {
    let whole = rectangle();
    // `rectangle` opens with `0 500 hsbw`.
    let opening = [number(0), number(500), vec![HSBW]].concat().len();
    let (head, tail) = whole.split_at(opening);
    let mut body = head.to_vec();
    for (operands, command) in hints {
        for operand in *operands {
            body.extend(number(*operand));
        }
        body.extend_from_slice(command);
    }
    body.extend_from_slice(tail);
    body.extend_from_slice(after);
    body
}

const VSTEM: &[u8] = &[3];
const VSTEM3: &[u8] = &[12, 1];

/// The restated program's charstrings, judged whole.
fn runs_whole(restated: &super::FormatFollowed) -> charstrings::Judged {
    let [clear, encrypted, fixed] = restated.lengths;
    charstrings::judge(
        &restated.program,
        Portions {
            clear,
            encrypted,
            fixed_included: fixed > 0,
        },
    )
}

/// Section 6.4, page 54: `vstem3`'s centres must be evenly spaced. `cweb.pdf`'s `/T` states
/// `0 69 202 69 403 69`, centres 202 then 201 apart; the three zones are written as `vstem`s by
/// the same numbers, which section 6.4 lets one charstring hold.
#[test]
fn a_vstem3_of_uneven_centres_is_written_as_the_three_zones_it_declares() {
    let a = hinted(&[(&[0, 69, 202, 69, 403, 69], VSTEM3)], &[]);
    let (data, portions) = program_drawing(PRIVATE, &zeros(), &a);
    assert!(judge(&data, portions).conforms());
    assert!(
        charstrings::judge(&data, portions)
            .departures
            .iter()
            .any(|departure| matches!(departure.fault, RunFault::StemThreeUneven(_)))
    );
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    assert_eq!(restated.hints.stem_threes, 1);
    assert_eq!(restated.hints.trailing, 0);
    assert!(runs_whole(&restated).conforms());
    let text = decrypted(&restated.program, restated.lengths);
    assert!(
        holds(&text, "/A 39 RD "),
        "one byte longer than the 38 written"
    );
}

/// Section 6.4, page 54: a charstring using `vstem3` "must not use vstem commands".
#[test]
fn a_vstem3_beside_a_vstem_is_written_as_one_stem_commands() {
    let a = hinted(
        &[(&[0, 50, 200, 50, 400, 50], VSTEM3), (&[460, 20], VSTEM)],
        &[],
    );
    let (data, portions) = program_drawing(PRIVATE, &zeros(), &a);
    let found = charstrings::judge(&data, portions);
    assert!(
        found
            .departures
            .iter()
            .all(|departure| matches!(departure.fault, RunFault::StemFormsMixed(_))),
        "{:?}",
        found.departures
    );
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    assert_eq!(restated.hints.stem_threes, 1);
    assert!(runs_whole(&restated).conforms());
}

/// Page 51: `endchar` ends the outline, so bytes after it are read by nothing and are removed.
#[test]
fn bytes_after_a_glyphs_endchar_are_removed() {
    let a = hinted(&[], &[139, 139]);
    let (data, portions) = program_drawing(PRIVATE, &zeros(), &a);
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    assert_eq!(restated.hints.trailing, 1);
    assert_eq!(restated.hints.stem_threes, 0);
    assert!(runs_whole(&restated).conforms());
}

/// Section 6.4 forbids overlapping `vstem` zones, so uneven zones that overlap cannot be written
/// as `vstem`s and the program is refused by the departure.
#[test]
fn uneven_zones_that_overlap_are_refused_by_name() {
    let a = hinted(&[(&[0, 100, 50, 100, 101, 100], VSTEM3)], &[]);
    let (data, portions) = program_drawing(PRIVATE, &zeros(), &a);
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Runs(departure)) => {
            assert!(
                matches!(departure.fault, RunFault::StemThreeUneven(_)),
                "{departure}"
            );
        }
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// Section 8.2: `dotsection`s come in pairs; which outline section an odd one meant is the
/// producer's, and the program is refused by it.
#[test]
fn a_charstring_departure_not_restated_is_refused_by_name() {
    let a = hinted(&[(&[], &[12, 0])], &[]);
    let (data, portions) = program_drawing(PRIVATE, &zeros(), &a);
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Runs(departure)) => {
            assert_eq!(departure.fault, RunFault::DotsectionUnpaired, "{departure}");
        }
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// Section 6.4's `callsubr` (10) and `return` (11).
const CALLSUBR: u8 = 10;
const RETURN: u8 = 11;

/// [`rectangle`] split where its `0 500 hsbw` ends: the opening, and the outline after it, which
/// ends `closepath endchar`.
fn rectangle_split() -> (Vec<u8>, Vec<u8>) {
    let whole = rectangle();
    let opening = [number(0), number(500), vec![HSBW]].concat().len();
    let (head, tail) = whole.split_at(opening);
    (head.to_vec(), tail.to_vec())
}

/// Chapter 8, page 67: a charstring subroutine ends with `return`. `issue3207r.pdf`'s Janson
/// Text Bold holds `Subrs` 170, the outline of `E` and `F` after their sidebearings, ending
/// `closepath endchar return`, and each glyph calls it as its last command: the entry is written
/// ending `closepath return` and each glyph gains `endchar` after the call, so the commands run as
/// they ran and every outline is drawn as it was.
#[test]
fn a_subroutine_that_finishes_the_glyph_is_written_ending_with_return() {
    let (opening, outline) = rectangle_split();
    let entry = [outline.as_slice(), &[RETURN]].concat();
    let a = [opening.as_slice(), &number(0), &[CALLSUBR]].concat();
    let (data, portions) = program_calling(PRIVATE, &zeros(), &[&entry], &a);
    assert!(judge(&data, portions).conforms());
    let found = charstrings::judge(&data, portions);
    assert!(
        found.departures.iter().all(|departure| departure.fault
            == RunFault::SubroutineWithoutReturn
            && departure.subr == Some(0)),
        "{:?}",
        found.departures
    );
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    assert_eq!(restated.hints.returning, 1);
    assert_eq!(restated.hints.trailing, 0);
    assert_eq!(restated.hints.stem_threes, 0);
    assert!(runs_whole(&restated).conforms());
    let before = Program::parse(&data).expect("the source parses");
    let after = Program::parse(&restated.program).expect("the restatement parses");
    let glyph = before
        .glyph_names()
        .iter()
        .position(|name| name == "A")
        .and_then(|at| u16::try_from(at).ok())
        .expect("A is held");
    assert_eq!(
        super::glyphs_given::outline(&before, glyph).expect("drawn before"),
        super::glyphs_given::outline(&after, glyph).expect("drawn after"),
    );
}

/// The same entry called where the glyph states commands after the call: those commands never
/// ran, and with the entry returning they would, so the program is refused by the departure.
#[test]
fn a_finishing_subroutine_called_before_other_commands_is_refused_by_name() {
    let (opening, outline) = rectangle_split();
    let entry = [outline.as_slice(), &[RETURN]].concat();
    let a = [
        opening.as_slice(),
        &number(0),
        &[CALLSUBR],
        &number(100),
        &number(0),
        &[21],
    ]
    .concat();
    let (data, portions) = program_calling(PRIVATE, &zeros(), &[&entry], &a);
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Runs(departure)) => assert!(
            matches!(
                departure.fault,
                RunFault::SubroutineWithoutReturn | RunFault::AfterEndchar
            ),
            "{departure}"
        ),
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// Chapter 8's `callothersubr` (12 16), `pop` (12 17) and section 6.4's `setcurrentpoint`
/// (12 33).
const CALLOTHERSUBR: [u8; 2] = [12, 16];
const POP: [u8; 2] = [12, 17];
const SETCURRENTPOINT: [u8; 2] = [12, 33];

/// Section 8.4's `Subrs` 0 to 3, and at 4 a stems-only entry section 8.1's hint replacement
/// calls.
fn first_four_and_stems() -> Vec<Vec<u8>> {
    // `count entry callothersubr`: the arguments are the caller's.
    let call =
        |count: i32, entry: i32| [number(count), number(entry), CALLOTHERSUBR.to_vec()].concat();
    vec![
        [
            call(3, 0),
            POP.to_vec(),
            POP.to_vec(),
            SETCURRENTPOINT.to_vec(),
            vec![RETURN],
        ]
        .concat(),
        [call(0, 1), vec![RETURN]].concat(),
        [call(0, 2), vec![RETURN]].concat(),
        vec![RETURN],
        [number(100), number(50), vec![3, RETURN]].concat(),
    ]
}

/// [`rectangle`] with section 8.1's `4 1 3 callothersubr pop callsubr` after its sidebearing.
fn rectangle_replacing_hints() -> Vec<u8> {
    let (opening, outline) = rectangle_split();
    [
        opening,
        number(4),
        number(1),
        number(3),
        CALLOTHERSUBR.to_vec(),
        POP.to_vec(),
        vec![CALLSUBR],
        outline,
    ]
    .concat()
}

/// Chapter 8, page 68: a program using hint replacement includes `OtherSubrs`. `bug860632.pdf`'s
/// Helvetica and `issue4630.pdf`'s Verdana call entry 3 from `Subrs` 4 and define none: the array
/// is written with Appendix 3's null procedures and section 8.1's declining entry 3, and every
/// outline is drawn as it was (ADR 7973).
#[test]
fn hint_replacement_with_no_other_subrs_is_given_the_declining_array() {
    let subrs = first_four_and_stems();
    let subrs: Vec<&[u8]> = subrs.iter().map(Vec::as_slice).collect();
    let (data, portions) = program_calling(PRIVATE, &zeros(), &subrs, &rectangle_replacing_hints());
    let found = charstrings::judge(&data, portions);
    assert!(!found.flex);
    assert_eq!(
        found
            .departures
            .iter()
            .map(|departure| departure.fault)
            .collect::<Vec<_>>(),
        [RunFault::OtherSubrsAbsent]
    );
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    assert!(holds(
        &decrypted(&restated.program, restated.lengths),
        "/OtherSubrs [{} {} {} {pop 3}] def"
    ));
    let [clear, encrypted, fixed] = restated.lengths;
    let written = Portions {
        clear,
        encrypted,
        fixed_included: fixed > 0,
    };
    assert!(judge(&restated.program, written).conforms());
    assert!(runs_whole(&restated).conforms());
    let before = Program::parse(&data).expect("the source parses");
    let after = Program::parse(&restated.program).expect("the restatement parses");
    for glyph in 0..2 {
        assert_eq!(
            super::glyphs_given::outline(&before, glyph).expect("drawn before"),
            super::glyphs_given::outline(&after, glyph).expect("drawn after"),
        );
    }
}

/// The same program calling Flex's entry 1 too: Flex's procedures compute the curve, so no
/// array is written and the departure is refused by name.
#[test]
fn flex_with_no_other_subrs_is_refused_by_name() {
    let subrs = first_four_and_stems();
    let subrs: Vec<&[u8]> = subrs.iter().map(Vec::as_slice).collect();
    let (opening, outline) = rectangle_split();
    let a = [opening, number(1), vec![CALLSUBR], outline].concat();
    let (data, portions) = program_calling(PRIVATE, &zeros(), &subrs, &a);
    assert!(charstrings::judge(&data, portions).flex);
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Runs(departure)) => {
            assert_eq!(departure.fault, RunFault::OtherSubrsAbsent, "{departure}");
        }
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// Section 5.3 has `BlueValues` hold integers, and sections 5.4 and 5.5 the other blues arrays.
/// `issue845r.pdf`'s program states `[-10.000 0.000 515.000 …]` and `[-222.000 -216.000]`: the
/// same integers written as reals, so each is written without its fraction and the zones are the
/// producer's (ADR 8021).
#[test]
fn blues_written_as_reals_with_no_fraction_are_written_as_integers() {
    let private = "/BlueValues [-10.000 0.0 500 510.] def\n/OtherBlues[-200.000 -190]def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    let found = judge(&data, portions);
    assert_eq!(
        found
            .departures
            .iter()
            .map(|departure| departure.fault.clone())
            .collect::<Vec<_>>(),
        [
            Fault::BluesNotIntegers("BlueValues"),
            Fault::BluesNotIntegers("OtherBlues")
        ]
    );
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    let text = decrypted(&restated.program, restated.lengths);
    assert!(holds(&text, "/BlueValues [ -10 0 500 510 ] def"));
    assert!(holds(&text, "/OtherBlues[ -200 -190 ]def"));
    let [clear, encrypted, fixed] = restated.lengths;
    let written = Portions {
        clear,
        encrypted,
        fixed_included: fixed > 0,
    };
    assert!(judge(&restated.program, written).conforms());
}

/// A blues element with a fraction other than zeros is another zone than any integer: the
/// program is refused by name, unchanged.
#[test]
fn a_blues_element_with_a_fraction_is_refused_by_name() {
    let private = "/BlueValues [-10.5 0 500 510] def\n/MinFeature {16 16} def\n\
        /password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    match with_format_followed(&data, portions) {
        Err(NotFollowed::Departs(departure)) => {
            assert_eq!(departure.fault, Fault::BluesNotIntegers("BlueValues"));
        }
        other => panic!("expected a refusal, found {other:?}"),
    }
}

/// Section 6.4's `rmoveto` (21), `hmoveto` (22) and `vmoveto` (4), and `rlineto` (5).
const RMOVETO: u8 = 21;
const HMOVETO: u8 = 22;
const VMOVETO: u8 = 4;
const RLINETO: u8 = 5;

/// A rectangle whose bottom edge is a Flex sequence (section 8.3): from (100, 0) to (400, 0)
/// through a joining point at (250, −5), its moves written by `form`, which is given each move's
/// `dx` and `dy` and writes the command.
fn rectangle_with_flex(form: &dyn Fn(i32, i32) -> Vec<u8>) -> Vec<u8> {
    let (opening, _) = rectangle_split();
    let mut body = [opening, number(100), number(0), vec![RMOVETO]].concat();
    body.extend(number(1));
    body.push(CALLSUBR);
    // The reference point, then the two curves' six points, each relative to the one before.
    for (dx, dy) in [
        (150, 0),
        (-100, 0),
        (0, -5),
        (100, 0),
        (100, 0),
        (0, 5),
        (50, 0),
    ] {
        body.extend(form(dx, dy));
        body.extend(number(2));
        body.push(CALLSUBR);
    }
    for value in [50, 400, 0, 0] {
        body.extend(number(value));
    }
    body.push(CALLSUBR);
    for (dx, dy) in [(0, 700), (-300, 0)] {
        body.extend(number(dx));
        body.extend(number(dy));
        body.push(RLINETO);
    }
    body.extend([9, ENDCHAR]);
    body
}

/// Section 8.3 gives every point of a Flex sequence as an `rmoveto`. `issue2462.pdf`'s
/// `/Euro.taboldstyle` writes some as `vmoveto`, which section 6.4 makes the same move as
/// `0 dy rmoveto`: each such move is written as that `rmoveto`, and the program states, byte for
/// byte, what one writing `rmoveto` throughout states (ADR 8022).
#[test]
fn a_vmoveto_or_hmoveto_inside_flex_is_written_as_the_rmoveto_it_moves_as() {
    let subrs = first_four_and_stems();
    let subrs: Vec<&[u8]> = subrs.iter().map(Vec::as_slice).collect();
    let private = format!("{PRIVATE}/OtherSubrs [{{}} {{}} {{}} {{pop 3}}] def\n");
    let relative = |dx: i32, dy: i32| [number(dx), number(dy), vec![RMOVETO]].concat();
    let shortened = |dx: i32, dy: i32| match (dx, dy) {
        (0, dy) => [number(dy), vec![VMOVETO]].concat(),
        (dx, 0) => [number(dx), vec![HMOVETO]].concat(),
        (dx, dy) => relative(dx, dy),
    };
    let (wanted, wanted_portions) =
        program_calling(&private, &zeros(), &subrs, &rectangle_with_flex(&relative));
    assert!(charstrings::judge(&wanted, wanted_portions).conforms());
    let (data, portions) =
        program_calling(&private, &zeros(), &subrs, &rectangle_with_flex(&shortened));
    let found = charstrings::judge(&data, portions);
    assert!(
        found
            .departures
            .iter()
            .all(|departure| matches!(departure.fault, RunFault::FlexCommand(4 | 22))),
        "{:?}",
        found.departures
    );
    assert_ne!(found.departures, []);
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("a departure to restate");
    assert_eq!(restated.hints.flex_moves, 7);
    assert_eq!(
        decrypted(&restated.program, restated.lengths),
        decrypted(&wanted, [CLEAR.len(), wanted_portions.encrypted, 0])
    );
}

/// A program of `glyphs`, `.notdef` first, with `subrs` as its `Subrs` entries completed by
/// `subrs_end`, every charstring behind four zero bytes under section 7.3's encryption or, where
/// `encrypted` is false, stored as it is.
fn program_of(
    private: &str,
    subrs: &[&[u8]],
    subrs_end: &[u8],
    glyphs: &[(&str, &[u8])],
    encrypted: bool,
) -> (Vec<u8>, Portions) {
    let stored = |body: &[u8]| {
        if encrypted {
            encrypt(&[&[0u8; 4][..], body].concat(), 4330)
        } else {
            body.to_vec()
        }
    };
    let mut entries = format!("/Subrs {} array\n", subrs.len()).into_bytes();
    for (index, body) in subrs.iter().enumerate() {
        let bytes = stored(body);
        entries.extend(format!("dup {index} {} RD ", bytes.len()).into_bytes());
        entries.extend_from_slice(&bytes);
        entries.extend_from_slice(b" NP\n");
    }
    entries.extend_from_slice(subrs_end);
    let mut charstrings =
        format!("2 index /CharStrings {} dict dup begin\n", glyphs.len()).into_bytes();
    for (name, body) in glyphs {
        let bytes = stored(body);
        charstrings.extend(format!("/{name} {} RD ", bytes.len()).into_bytes());
        charstrings.extend_from_slice(&bytes);
        charstrings.extend_from_slice(b" ND\n");
    }
    let plain = [
        &b"\xa5\x5a\x00\xff"[..],
        b"dup /Private 8 dict dup begin\n\
          /RD{string currentfile exch readstring pop}executeonly def\n\
          /ND{noaccess def}executeonly def\n\
          /NP{noaccess put}executeonly def\n",
        private.as_bytes(),
        &entries,
        &charstrings,
        b"end\nend\nreadonly put\nnoaccess put\n\
          dup /FontName get exch definefont pop\nmark currentfile closefile\n",
    ]
    .concat();
    let cipher = encrypt(&plain, 55665);
    let portions = Portions {
        clear: CLEAR.len(),
        encrypted: cipher.len(),
        fixed_included: true,
    };
    ([CLEAR, &cipher, &zeros()].concat(), portions)
}

/// Sections 5.12 and 7.3 count with `lenIV` the bytes a charstring opens with, and no edition
/// gives `-1` a meaning; `issue7769.pdf` states it over charstrings stored as they are, which
/// `read-fonts` reads unencrypted. Written as section 5.12's 4, each charstring behind four bytes
/// under charstring encryption, the program runs the same commands (ADR 9182).
#[test]
fn a_negative_len_iv_is_written_as_four_over_the_same_commands() {
    let notdef = plain_glyph(250);
    let a = rectangle();
    let glyphs: [(&str, &[u8]); 2] = [(".notdef", &notdef), ("A", &a)];
    let private = format!("{PRIVATE}/lenIV -1 def\n");
    let (data, portions) = program_of(&private, &[], b"ND\n", &glyphs, false);
    assert!(matches!(
        judge(&data, portions).departures.as_slice(),
        [departure] if departure.fault == Fault::NegativeLenIv(-1)
    ));
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    let text = decrypted(&restated.program, restated.lengths);
    assert!(holds(&text, "/lenIV 4 def"));
    let wanted = program_of(
        &format!("{PRIVATE}/lenIV 4 def\n"),
        &[],
        b"ND\n",
        &glyphs,
        true,
    );
    assert_eq!(
        text,
        decrypted(&wanted.0, [CLEAR.len(), wanted.1.encrypted, 0])
    );
}

/// Section 2.4 opens the Private dictionary with `dup /Private <size> dict dup begin`, leaving it
/// on the operand stack, so `/Subrs <array> noaccess put` stores the array there: the entries a
/// glyph calls are held (`issue18548_reduced.pdf`, a hybrid font of section 9.2).
#[test]
fn subrs_completed_by_put_are_held() {
    let notdef = plain_glyph(250);
    let mut a = number(0);
    a.extend(number(500));
    a.push(HSBW);
    a.extend(number(0));
    a.push(CALLSUBR);
    a.push(ENDCHAR);
    let subr: &[u8] = &[RETURN];
    let glyphs: [(&str, &[u8]); 2] = [(".notdef", &notdef), ("A", &a)];
    let (data, portions) = program_of(PRIVATE, &[subr], b"noaccess put\n", &glyphs, true);
    assert!(judge(&data, portions).conforms());
    assert!(charstrings::judge(&data, portions).conforms());
}

/// `issue1905.pdf` states `/BlueValues [0 0]` inside `/OtherBlues [-216 0]`, two bottom zones
/// whose flat edge is 0, 0 units apart where sections 5.3 and 5.8 ask for 3. The inner zone aligns
/// nothing the outer does not align to the same edge, so it is taken out (ADR 9184).
#[test]
fn a_zone_inside_another_with_the_same_flat_edge_is_taken_out() {
    let private = "/BlueValues [0 0] def\n/OtherBlues [-16 0] def\n/MinFeature {16 16} def\n\
        /password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    assert!(matches!(
        judge(&data, portions).departures.as_slice(),
        [departure] if matches!(departure.fault, Fault::ZonesTooClose { family: false, apart: 0, least: 3 })
    ));
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    let text = decrypted(&restated.program, restated.lengths);
    assert!(holds(&text, "/BlueValues [ ] def"));
    assert!(holds(&text, "/OtherBlues [-16 0] def"));
    assert!(!restated.blue_scale_restated);
}

/// Two zones closer than section 5.8 allows where neither lies inside the other with the same flat
/// edge: which edge goes is the producer's, and the departure is refused by name.
#[test]
fn zones_too_close_with_neither_redundant_are_refused() {
    let private = "/BlueValues [0 0] def\n/OtherBlues [-16 -1] def\n/MinFeature {16 16} def\n\
        /password 5839 def\n";
    let (data, portions) = program(private, &zeros());
    assert!(matches!(
        with_format_followed(&data, portions),
        Err(NotFollowed::Departs(departure)) if matches!(departure.fault, Fault::ZonesTooClose { .. })
    ));
}

/// `seac`'s accented glyph: its `hsbw` with `sidebearing` and `width`, the grave accent at `adx`
/// (section 6.4, pages 50 and 51; `StandardEncoding`'s codes 65 and 193).
fn accented(sidebearing: i32, width: i32, adx: i32) -> Vec<u8> {
    let mut body = number(sidebearing);
    body.extend(number(width));
    body.push(HSBW);
    for operand in [-10, adx, 0, 65, 193] {
        body.extend(number(operand));
    }
    body.extend([12, 6]);
    body
}

/// `grave`: a small square on its own `hsbw`, sidebearing -10.
fn grave() -> Vec<u8> {
    let mut body = number(-10);
    body.extend(number(200));
    body.push(HSBW);
    for (dx, dy, command) in [(0, 600, 21), (50, 0, 5), (0, 50, 5), (-50, 0, 5)] {
        body.extend(number(dx));
        body.extend(number(dy));
        body.push(command);
    }
    body.extend([9, ENDCHAR]);
    body
}

/// Section 6.4 (page 51) has the `hsbw` beginning an accented glyph be its base glyph's.
/// `issue845r.pdf`'s `/Igrave` states sidebearing 18 over `/I`'s 75: written with the base
/// glyph's sidebearing and `adx` raised by the difference, every point lands where it landed
/// (ADR 9183). A width other than the base glyph's is the glyph's advance, and stays refused.
#[test]
fn an_accented_glyphs_sidebearing_is_written_as_its_base_glyphs() {
    let notdef = plain_glyph(250);
    let a = rectangle();
    let grave = grave();
    let departing = accented(20, 500, 150);
    let glyphs: [(&str, &[u8]); 4] = [
        (".notdef", &notdef),
        ("A", &a),
        ("grave", &grave),
        ("Agrave", &departing),
    ];
    let (data, portions) = program_of(PRIVATE, &[], b"ND\n", &glyphs, true);
    assert!(matches!(
        charstrings::judge(&data, portions).departures.as_slice(),
        [departure] if departure.fault == RunFault::SeacWidth
    ));
    let restated = with_format_followed(&data, portions)
        .expect("restated")
        .expect("it departed");
    assert_eq!(restated.hints.seac_sidebearings, 1);
    let wanted_glyph = accented(0, 500, 170);
    let wanted: [(&str, &[u8]); 4] = [
        (".notdef", &notdef),
        ("A", &a),
        ("grave", &grave),
        ("Agrave", &wanted_glyph),
    ];
    let wanted = program_of(PRIVATE, &[], b"ND\n", &wanted, true);
    assert_eq!(
        decrypted(&restated.program, restated.lengths),
        decrypted(&wanted.0, [CLEAR.len(), wanted.1.encrypted, 0])
    );

    let wider = accented(0, 600, 150);
    let glyphs: [(&str, &[u8]); 4] = [
        (".notdef", &notdef),
        ("A", &a),
        ("grave", &grave),
        ("Agrave", &wider),
    ];
    let (data, portions) = program_of(PRIVATE, &[], b"ND\n", &glyphs, true);
    assert!(matches!(
        with_format_followed(&data, portions),
        Err(NotFollowed::Runs(departure)) if departure.fault == RunFault::SeacWidth
    ));
}
