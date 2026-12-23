//! One content stream that needs several repairs at once carries every one of them, each made of
//! the bytes the one before it left (ISO 32000-2 §7.8.2's one sequence of instructions, ADR 9855).
//!
//! Each fixture is one stream whose written form is worked out by hand from the clauses: §7.3.4.3's
//! assumed digit, §7.3.3's period, §8.9.7's data between `ID` and `EI`, and the value ISO 19005's
//! interpolation rows require.

use super::*;
use pdf_syntax::Token;

const FILTERS: &str = "file-structure/inline-image-filters";
const SMOOTHING: &str = "graphics/inline-image-interpolation-is-off";
const VALUES: &str = "implementation-limits/values-written-in-content-streams";
const TWO_B: Target = Target::Two(Level::B);

fn a_page(content: &[u8]) -> Vec<u8> {
    let mut drawn = b"0 0 1 rg 10 10 50 50 re f ".to_vec();
    drawn.extend_from_slice(content);
    Conforming {
        contents: Some((String::new(), drawn)),
        ..Conforming::part_two()
    }
    .build()
}

/// An inline image of the one sample `80`, under `LZWDecode` spelled in hexadecimal digits, that
/// asks to be smoothed; `after` stands between the digits' end marker and `EI`.
fn a_smoothed_lzw_image(after: &str) -> Vec<u8> {
    let mut digits = String::new();
    for byte in lzw_literals(&[0x80]) {
        write!(digits, "{byte:02X}").expect("a string takes text");
    }
    format!(
        "q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F [/AHx /LZW] /I true ID \
         {digits}>{after} EI Q"
    )
    .into_bytes()
}

fn smoothing_granted() -> Authorisations {
    Authorisations {
        image_smoothing: true,
        ..Authorisations::default()
    }
}

/// `content` split at its one inline image: what stands before the data, the decoded sample, and
/// what stands after `EI`.
fn around_the_image(content: &[u8]) -> (String, Vec<u8>, String) {
    let empty = Document::open(Conforming::part_two().build()).expect("the fixture opens");
    let mut lexer = pdf_syntax::Lexer::new(content);
    loop {
        lexer.skip_whitespace();
        let token = lexer.next_token().expect("a BI");
        if matches!(token, Token::Keyword(b"BI")) {
            break;
        }
    }
    let scan = pdf_model::inline_image::scan(
        &empty,
        content,
        lexer.position(),
        &pdf_syntax::Dictionary::new(),
        true,
    );
    let image = scan.image.expect("the image reads");
    assert!(scan.repairs.is_empty(), "read as stated");
    assert!(scan.unread_data.is_none(), "no byte before EI is unread");
    let data = content
        .windows(4)
        .position(|window| window == b" ID ")
        .expect("an ID");
    (
        String::from_utf8(content[..data].to_vec()).expect("ASCII"),
        empty
            .decoded_stream_data(&image)
            .expect("it decodes")
            .to_vec(),
        String::from_utf8(content[scan.resume..].to_vec()).expect("ASCII"),
    )
}

fn conforming_contents(report: &Converted, output: Option<Vec<u8>>) -> Vec<u8> {
    let output = written(report, output);
    // One conversion writes them all: none is left for a second one over the output.
    assert_eq!(conversion(report).settled, [] as [&str; 0]);
    let held = holds(&output, TWO_B);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    decoded_contents(&output)
}

/// Two repairs of one image: the entry's value, which moves the data, then the data and its filter.
#[test]
fn an_lzw_inline_image_that_asks_to_be_smoothed_converts() {
    let source = a_page(&a_smoothed_lzw_image(""));
    let (report, output) = convert(&source, TWO_B, smoothing_granted());
    assert_eq!(
        decision(&report, FILTERS),
        Decision::Mechanical(Rewrite::InlineFlateInsteadOfLzw)
    );
    assert!(matches!(
        decision(&report, SMOOTHING),
        Decision::Authorised { .. }
    ));
    let contents = conforming_contents(&report, output);
    let (before, sample, after) = around_the_image(&contents);
    assert_eq!(
        before,
        "0 0 1 rg 10 10 50 50 re f q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 \
         /F /FlateDecode /I false"
    );
    assert_eq!(sample, [0x80]);
    assert_eq!(after, " Q");
}

/// Four repairs, each before or after the image whose data the third makes another length: the
/// digit, the entry, the data and a period on each side of it.
#[test]
fn a_digit_an_entry_the_data_and_two_periods_are_written_into_one_stream() {
    let mut content = b"/P << /X <414> >> BDC EMC 0 0 m 3000000000 0 l n ".to_vec();
    content.extend(a_smoothed_lzw_image(""));
    content.extend_from_slice(b" 0 0 m 0 3000000000 l n");
    let (report, output) = convert(&a_page(&content), TWO_B, smoothing_granted());
    assert_eq!(
        decision(&report, VALUES),
        Decision::Mechanical(Rewrite::IntegerWrittenAsReal)
    );
    let contents = conforming_contents(&report, output);
    let (before, sample, after) = around_the_image(&contents);
    assert_eq!(
        before,
        "0 0 1 rg 10 10 50 50 re f /P << /X <4140> >> BDC EMC 0 0 m 3000000000. 0 l n \
         q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /FlateDecode /I false"
    );
    assert_eq!(sample, [0x80]);
    assert_eq!(after, " Q 0 0 m 0 3000000000. l n");
}

/// Three repairs of one image, the first of which shortens its data: §7.4.2's `>` ends what the
/// image's decoding reads, the three bytes after it are cut under `content-as-drawn`, and the
/// entry and the filter are then those of an image that reads as it is stated.
#[test]
fn data_no_decoding_reads_is_cut_before_the_entry_and_the_filter_are_written() {
    let source = a_page(&a_smoothed_lzw_image("XYZ"));
    let text = pdf_archive_convert::profiles::named("as-shown")
        .expect("a shipped profile")
        .text;
    let config = pdf_archive_convert::Configuration::read(text, TWO_B).expect("it reads");
    let plan = ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(TWO_B),
        ..plan_from(text, TWO_B)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    let contents = conforming_contents(&report, output);
    let (before, sample, after) = around_the_image(&contents);
    assert!(
        before.ends_with("/F /FlateDecode /I false"),
        "one image, its three repairs: {before}"
    );
    assert_eq!(sample, [0x80]);
    assert_eq!(after, " Q");
    assert!(!contents.windows(3).any(|window| window == b"XYZ"));
}
