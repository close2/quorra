//! Adobe Type 1 Font Format's structure, held one rule at a time: a program built to the
//! specification conforms, and the same program with one defect departs exactly there.

use std::fmt::Write as _;

use super::{C1, C2, Dictionary, EEXEC_KEY, Fault, Kind, MOST_DEPARTURES, Portions, judge};

/// A program's parts as text, each replaceable by a test: the clear text up to `eexec`, the
/// Private dictionary's entries, its `Subrs`, its `CharStrings` and what ends the decrypted text.
#[derive(Clone)]
pub(super) struct Parts {
    clear: Vec<u8>,
    pub(super) private: Vec<u8>,
    pub(super) subrs: Vec<u8>,
    pub(super) charstrings: Vec<u8>,
    ending: Vec<u8>,
    fixed: Vec<u8>,
}

/// Five bytes standing for a charstring, which nothing here interprets.
const CHARSTRING: &[u8] = b"\x01\x02\x03\x04\x05";

/// `/name count RD bytes ND`, the form section 2.4 writes a glyph in.
pub(super) fn glyph(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut out = format!("/{name} {} RD ", bytes.len()).into_bytes();
    out.extend_from_slice(bytes);
    out.extend_from_slice(b" ND\n");
    out
}

/// `dup index count RD bytes NP`, the form section 2.4 writes a subroutine in.
pub(super) fn subr(index: i64, bytes: &[u8]) -> Vec<u8> {
    let mut out = format!("dup {index} {} RD ", bytes.len()).into_bytes();
    out.extend_from_slice(bytes);
    out.extend_from_slice(b" NP\n");
    out
}

/// A program as section 2.3's example lays one out, with a glyph `A` and one subroutine.
pub(super) fn conforming() -> Parts {
    Parts {
        clear: b"%!FontType1-1.1: Test 001.000\n\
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
            currentfile eexec\n"
            .to_vec(),
        private: b"/RD{string currentfile exch readstring pop}executeonly def\n\
            /ND{noaccess def}executeonly def\n\
            /NP{noaccess put}executeonly def\n\
            /BlueValues [-10 0 500 510] def\n\
            /MinFeature {16 16} def\n\
            /password 5839 def\n"
            .to_vec(),
        subrs: [
            b"/Subrs 1 array\n".to_vec(),
            subr(0, CHARSTRING),
            b"ND\n".to_vec(),
        ]
        .concat(),
        charstrings: [glyph(".notdef", CHARSTRING), glyph("A", CHARSTRING)].concat(),
        ending: b"end\nend\nreadonly put\nnoaccess put\n\
            dup /FontName get exch definefont pop\nmark currentfile closefile\n"
            .to_vec(),
        fixed: [
            b"0000000000000000000000000000000000000000000000000000000000000000\n".repeat(8),
            b"cleartomark\n".to_vec(),
        ]
        .concat(),
    }
}

/// The encryption method of section 7.1, from `key`.
pub(super) fn encrypt(plain: &[u8], key: u16) -> Vec<u8> {
    let mut r = key;
    plain
        .iter()
        .map(|&byte| {
            let cipher = byte ^ r.to_be_bytes()[0];
            r = u16::from(cipher)
                .wrapping_add(r)
                .wrapping_mul(C1)
                .wrapping_add(C2);
            cipher
        })
        .collect()
}

impl Parts {
    /// The decrypted text of the encrypted portion.
    fn plain(&self) -> Vec<u8> {
        [
            b"dup /Private 8 dict dup begin\n".to_vec(),
            self.private.clone(),
            self.subrs.clone(),
            b"2 index /CharStrings 2 dict dup begin\n".to_vec(),
            self.charstrings.clone(),
            self.ending.clone(),
        ]
        .concat()
    }

    /// The encrypted portion in binary, its four random bytes chosen as section 7.2 asks: the
    /// first not white space, and not all four hexadecimal digits.
    fn cipher(&self) -> Vec<u8> {
        let cipher = encrypt(
            &[[0xa5, 0x5a, 0x00, 0xff].as_slice(), &self.plain()].concat(),
            EEXEC_KEY,
        );
        assert!(!b" \t\r\n".contains(&cipher[0]));
        assert!(!cipher[..4].iter().all(u8::is_ascii_hexdigit));
        cipher
    }

    /// The program and its portions.
    pub(super) fn program(&self) -> (Vec<u8>, Portions) {
        self.with_encrypted(&self.cipher())
    }

    fn with_encrypted(&self, encrypted: &[u8]) -> (Vec<u8>, Portions) {
        let program = [self.clear.as_slice(), encrypted, &self.fixed].concat();
        let portions = Portions {
            clear: self.clear.len(),
            encrypted: encrypted.len(),
            fixed_included: true,
        };
        (program, portions)
    }

    fn faults(&self) -> Vec<Fault> {
        let (program, portions) = self.program();
        faults_of(&program, portions)
    }

    fn private_with(mut self, extra: &str) -> Self {
        self.private.extend_from_slice(extra.as_bytes());
        self
    }

    fn private_replacing(mut self, from: &str, to: &str) -> Self {
        self.private = replaced(&self.private, from, to);
        self
    }
}

fn replaced(text: &[u8], from: &str, to: &str) -> Vec<u8> {
    let at = text
        .windows(from.len())
        .position(|window| window == from.as_bytes())
        .expect("the fixture holds the text");
    [
        &text[..at],
        to.as_bytes(),
        &text[at.saturating_add(from.len())..],
    ]
    .concat()
}

fn faults_of(program: &[u8], portions: Portions) -> Vec<Fault> {
    judge(program, portions)
        .departures
        .into_iter()
        .map(|departure| departure.fault)
        .collect()
}

#[test]
fn a_program_built_to_the_specification_conforms() {
    // Section 2.3's example's shape: `%!`, the clear text ending in eexec, Private and
    // CharStrings in the encrypted portion, then 512 zeros and cleartomark.
    let (program, portions) = conforming().program();
    let judged = judge(&program, portions);
    assert!(judged.conforms(), "{:?}", judged.departures);
}

#[test]
fn a_program_not_opening_with_the_comment_departs_at_its_first_byte() {
    // Section 2.3: every Type 1 font program begins with `%!`.
    let mut parts = conforming();
    parts.clear = replaced(&parts.clear, "%!", "% ");
    assert_eq!(parts.faults(), vec![Fault::NoOpeningComment]);
}

#[test]
fn a_clear_text_portion_not_ending_in_eexec_departs() {
    // Section 2.3: the clear-text portion ends with an invocation of eexec.
    let (program, mut portions) = conforming().program();
    portions.clear -= 10;
    portions.encrypted += 10;
    let found = faults_of(&program, portions);
    assert_eq!(found.first(), Some(&Fault::ClearTextEnd), "{found:?}");
}

#[test]
fn the_fixed_content_portion_is_held_to_512_zeros_and_cleartomark() {
    // Section 2.3: the encrypted text is followed by 512 zeros, white space allowed among them,
    // and cleartomark; §9.9's /Length3 of 0 says the portion was left out.
    let mut short = conforming();
    short.fixed = replaced(&short.fixed, "0\n", "\n");
    assert_eq!(short.faults(), vec![Fault::FewZeros(511)]);

    let mut unmarked = conforming();
    unmarked.fixed = replaced(&unmarked.fixed, "cleartomark", "cleartomarks");
    assert_eq!(unmarked.faults(), vec![Fault::NoCleartomark]);

    let mut absent = conforming();
    absent.fixed.clear();
    assert_eq!(absent.faults(), vec![Fault::NoFixedContent]);
    let (program, mut portions) = absent.program();
    portions.fixed_included = false;
    assert_eq!(faults_of(&program, portions), vec![]);
}

#[test]
fn a_hexadecimal_encrypted_portion_is_read_and_held_to_section_7_2() {
    // Section 7.2: eexec reads either form, telling them apart by the first four bytes, and white
    // space may come between the digits anywhere but among the first eight.
    let parts = conforming();
    let hex: String = parts
        .cipher()
        .chunks(32)
        .fold(String::new(), |mut hex, line| {
            for byte in line {
                let _ = write!(hex, "{byte:02x}");
            }
            hex.push('\n');
            hex
        });
    let (program, portions) = parts.with_encrypted(hex.as_bytes());
    assert_eq!(faults_of(&program, portions), vec![]);

    let early = format!("{} {}", &hex[..4], &hex[4..]);
    let (program, portions) = parts.with_encrypted(early.as_bytes());
    assert_eq!(faults_of(&program, portions), vec![Fault::WhiteSpaceEarly]);

    let broken = format!("{}g{}", &hex[..20], &hex[21..]);
    let (program, portions) = parts.with_encrypted(broken.as_bytes());
    assert_eq!(faults_of(&program, portions), vec![Fault::NotHexadecimal]);
}

#[test]
fn an_encrypted_portion_shorter_than_its_random_bytes_is_one_departure() {
    // Section 7.2: eexec encryption puts four random bytes in front; with fewer nothing decrypts,
    // and the dictionaries it would hold are not reported missing on top.
    let parts = conforming();
    let (program, portions) = parts.with_encrypted(b"\xff\xfe\xfd");
    assert_eq!(
        faults_of(&program, portions),
        vec![Fault::EncryptedShort(3)]
    );
}

#[test]
fn the_first_ciphertext_byte_is_not_white_space() {
    // Section 7.2: the first ciphertext byte is not blank, tab, carriage return or line feed.
    let parts = conforming();
    let mut cipher = parts.cipher();
    cipher[0] = b' ';
    let (program, portions) = parts.with_encrypted(&cipher);
    assert!(faults_of(&program, portions).contains(&Fault::WhiteSpaceFirst));
}

#[test]
fn a_decrypted_portion_without_closefile_departs() {
    // Section 2.4: `currentfile closefile` ends eexec's operation.
    let mut parts = conforming();
    parts.ending = replaced(&parts.ending, "closefile", "pop");
    assert_eq!(parts.faults(), vec![Fault::NoCloseFile]);
}

#[test]
fn font_type_is_one_and_present() {
    // Section 2.3: FontType is 1 for every Type 1 font program.
    let mut three = conforming();
    three.clear = replaced(&three.clear, "/FontType 1", "/FontType 3");
    assert_eq!(three.faults(), vec![Fault::FontType]);
    let mut none = conforming();
    none.clear = replaced(&none.clear, "/FontType 1 def\n", "");
    assert_eq!(
        none.faults(),
        vec![Fault::Missing(Dictionary::Font, "FontType")]
    );
}

#[test]
fn the_private_dictionarys_required_entries_are_present() {
    // Sections 5.3 and 5.13 and Appendix 1: BlueValues, MinFeature and password are required, and
    // Subrs where OtherSubrs is.
    for (entry, line) in [
        ("BlueValues", "/BlueValues [-10 0 500 510] def\n"),
        ("MinFeature", "/MinFeature {16 16} def\n"),
        ("password", "/password 5839 def\n"),
    ] {
        let parts = conforming().private_replacing(line, "");
        assert_eq!(
            parts.faults(),
            vec![Fault::Missing(Dictionary::Private, entry)],
            "{entry}"
        );
    }
    let mut no_subrs = conforming().private_with("/OtherSubrs [{} {} {}] ND\n");
    assert_eq!(no_subrs.faults(), vec![]);
    no_subrs.subrs.clear();
    assert_eq!(
        no_subrs.faults(),
        vec![Fault::Missing(Dictionary::Private, "Subrs")]
    );
}

#[test]
fn the_charstrings_hold_notdef_and_no_glyph_named_as_a_procedure() {
    // Section 2.4: a `.notdef` is required, and no glyph may take the name of RD, ND or the
    // names standing for them.
    let mut no_notdef = conforming();
    no_notdef.charstrings = glyph("A", CHARSTRING);
    assert_eq!(no_notdef.faults(), vec![Fault::NoNotdef]);
    let mut undefined = conforming();
    undefined.charstrings = replaced(&undefined.charstrings, "\x05 ND\n/A", "\x05\n/A");
    assert_eq!(
        undefined.faults(),
        vec![Fault::NotDefined(".notdef".into())]
    );
    let mut named = conforming();
    named.charstrings.extend(glyph("ND", CHARSTRING));
    assert_eq!(named.faults(), vec![Fault::ProcedureName("ND".into())]);
}

#[test]
fn a_charstrings_bytes_follow_one_blank_and_stay_inside_the_portion() {
    // Section 2.4: RD is followed by exactly one blank and then the count of binary bytes.
    let mut tab = conforming();
    tab.charstrings = replaced(&tab.charstrings, "/A 5 RD ", "/A 5 RD\t");
    assert_eq!(tab.faults(), vec![Fault::NotOneBlank]);
    let mut past = conforming();
    past.charstrings = replaced(&past.charstrings, "/A 5 RD", "/A 99999 RD");
    // Nothing after the charstring is read, so the closefile it hides is not reported as well.
    assert_eq!(past.faults(), vec![Fault::CharstringPastEnd(99_999)]);
}

#[test]
fn every_charstring_holds_its_len_iv_random_bytes() {
    // Sections 5.12 and 7.3: lenIV random bytes open every charstring, and lenIV counts bytes.
    let long = conforming().private_with("/lenIV 6 def\n");
    let found = long.faults();
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.contains(&Fault::CharstringShort {
        what: "Subrs entry 0".into(),
        length: 5,
        len_iv: 6
    }));
    let negative = conforming().private_with("/lenIV -1 def\n");
    assert_eq!(negative.faults(), vec![Fault::NegativeLenIv(-1)]);
}

#[test]
fn subroutines_are_put_inside_their_array_once_each() {
    // Section 2.4's Subrs: an array of the length the program declares.
    let mut outside = conforming();
    outside.subrs = [
        b"/Subrs 1 array\n".to_vec(),
        subr(1, CHARSTRING),
        b"ND\n".to_vec(),
    ]
    .concat();
    assert_eq!(
        outside.faults(),
        vec![Fault::SubrIndex {
            index: 1,
            declared: 1
        }]
    );
    let mut twice = conforming();
    twice.subrs = [
        b"/Subrs 2 array\n".to_vec(),
        subr(0, CHARSTRING),
        subr(0, CHARSTRING),
        b"ND\n".to_vec(),
    ]
    .concat();
    assert_eq!(twice.faults(), vec![Fault::SubrRepeated(0)]);
}

#[test]
fn the_encoding_assigns_names_to_codes_inside_its_array() {
    // Section 2.3: the Encoding array associates character codes with character names.
    let mut outside = conforming();
    outside.clear = replaced(&outside.clear, "dup 65 /A put", "dup 256 /A put");
    assert_eq!(
        outside.faults(),
        vec![Fault::EncodingCode {
            code: 256,
            declared: 256
        }]
    );
    let mut number = conforming();
    number.clear = replaced(&number.clear, "dup 65 /A put", "dup 65 7 put");
    assert_eq!(number.faults(), vec![Fault::EncodingNotName(65)]);
    let mut standard = conforming();
    standard.clear = replaced(
        &standard.clear,
        "256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\nreadonly def",
        "StandardEncoding def",
    );
    assert_eq!(standard.faults(), vec![]);
}

#[test]
fn the_blues_are_integer_pairs_in_order_within_their_count() {
    // Sections 5.3 to 5.5.
    let blues = |value: &str| {
        conforming()
            .private_replacing("[-10 0 500 510]", value)
            .faults()
    };
    assert_eq!(blues("[-10 0 500]"), vec![Fault::BluesOdd("BlueValues")]);
    assert_eq!(
        blues("[0 -10 500 510]"),
        vec![Fault::BluesPairDescending {
            key: "BlueValues",
            pair: 0
        }]
    );
    assert_eq!(
        blues("[-10 0.5 500 510]"),
        vec![Fault::BluesNotIntegers("BlueValues")]
    );
    assert_eq!(
        blues("[0 5 100 105 200 205 300 305 400 405 500 505 600 605 700 705]"),
        vec![Fault::BluesPairs {
            key: "BlueValues",
            pairs: 8
        }]
    );
    assert_eq!(blues("[]"), vec![]);
}

#[test]
fn alignment_zones_keep_their_distance_and_their_height_under_blue_scale() {
    // Sections 5.3, 5.4 and 5.8's note: zones at least 2 × BlueFuzz + 1 apart; section 5.6:
    // (pointsize − 0.49) × the tallest zone below 240, which with BlueScale = (pointsize − 0.49)
    // ÷ 240 is BlueScale × the tallest zone below 1.
    let close = conforming().private_with("/OtherBlues [-200 -190 -14 -12] def\n");
    assert_eq!(
        close.faults(),
        vec![Fault::ZonesTooClose {
            family: false,
            apart: 2,
            least: 3
        }]
    );
    let fuzzless =
        conforming().private_with("/OtherBlues [-200 -190 -14 -12] def\n/BlueFuzz 0 def\n");
    assert_eq!(fuzzless.faults(), vec![]);
    let tall = conforming().private_replacing("[-10 0 500 510]", "[-30 0 500 510]");
    assert_eq!(tall.faults(), vec![Fault::BlueScaleTooLarge { height: 30 }]);
    let scaled = conforming()
        .private_replacing("[-10 0 500 510]", "[-30 0 500 510]")
        .private_with("/BlueScale 0.03 def\n");
    assert_eq!(scaled.faults(), vec![]);
}

#[test]
fn stem_widths_are_counted_and_sorted() {
    // Section 5.9: StdHW and StdVW one number each, StemSnapH and StemSnapV up to twelve,
    // increasing.
    let two = conforming().private_with("/StdHW [30 40] def\n");
    assert_eq!(
        two.faults(),
        vec![Fault::StemCount {
            key: "StdHW",
            found: 2
        }]
    );
    let unsorted = conforming().private_with("/StemSnapV [40 30] def\n");
    assert_eq!(unsorted.faults(), vec![Fault::StemsUnsorted("StemSnapV")]);
    let sorted = conforming().private_with("/StemSnapV [30 40] def\n/StdVW [35] def\n");
    assert_eq!(sorted.faults(), vec![]);
}

#[test]
fn an_entry_of_another_type_than_figure_2b_gives_it_departs() {
    // Figure 2b: ForceBold is a boolean, FontName a name.
    let bold = conforming().private_with("/ForceBold 1 def\n");
    assert_eq!(
        bold.faults(),
        vec![Fault::EntryKind {
            dictionary: Dictionary::Private,
            key: "ForceBold",
            expected: Kind::Boolean
        }]
    );
    let mut named = conforming();
    named.clear = replaced(&named.clear, "/FontName /Test", "/FontName (Test)");
    assert_eq!(
        named.faults(),
        vec![Fault::EntryKind {
            dictionary: Dictionary::Font,
            key: "FontName",
            expected: Kind::Name
        }]
    );
}

#[test]
fn language_group_one_asks_for_rnd_stem_up() {
    // Section 5.11: a font of language group 1 also includes RndStemUp.
    let without = conforming().private_with("/LanguageGroup 1 def\n");
    assert_eq!(
        without.faults(),
        vec![Fault::Missing(Dictionary::Private, "RndStemUp")]
    );
    let with = conforming().private_with("/LanguageGroup 1 def\n/RndStemUp false def\n");
    assert_eq!(with.faults(), vec![]);
}

#[test]
fn departures_past_the_bound_are_counted_not_listed() {
    // A defect repeated in every subroutine is listed up to the bound and counted past it.
    let mut parts = conforming().private_with("/lenIV 6 def\n");
    let mut subrs = b"/Subrs 100 array\n".to_vec();
    for index in 0..100 {
        subrs.extend(subr(index, CHARSTRING));
    }
    subrs.extend_from_slice(b"ND\n");
    parts.subrs = subrs;
    let (program, portions) = parts.program();
    let judged = judge(&program, portions);
    assert_eq!(judged.departures.len(), MOST_DEPARTURES);
    assert_eq!(judged.count(), 102);
}

#[test]
fn a_departure_is_located_in_the_program() {
    // The place is the ciphertext byte that decrypts to the departing entry.
    let parts = conforming().private_with("/ForceBold 1 def\n");
    let (program, portions) = parts.program();
    let judged = judge(&program, portions);
    let at = judged.departures[0].at;
    let plain_at = parts
        .plain()
        .windows(10)
        .position(|window| window == b"/ForceBold")
        .expect("the entry");
    assert_eq!(at, parts.clear.len() + 4 + plain_at);
}
