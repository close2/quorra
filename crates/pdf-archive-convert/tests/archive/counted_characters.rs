//! A character this reader counted on to, past the last code a range of a font's `/ToUnicode` defines,
//! is written into an archive as this reader's (ISO 32000-2 §9.10.3; ADR 10626, `doc/questions/A2839`).
//!
//! §9.10.3 lets the last byte of a range's destination count to 255 and calls the result past it
//! undefined; §9.10.2 lets a processor choose a character there. So `<0000> <01FF> <B2F0>` defines codes
//! 0x00 to 0x0F, and code 0x30 is undefined, which this reader reads as U+B320, `B2F0 + 30`. Every
//! expected value here is that sum.

use super::annotation_flags::shipped;
use super::every_loss_stated::converted_with_statement;
use super::maps_written_again::{a_font_mapped, nameless_program, ranges, text};
use super::redrawn::{Font, a_page, redrawing};
use super::statement::stated;
use super::*;
use pdf_archive_convert::ArchivePlan;

const B: Target = Target::Two(Level::B);
const U: Target = Target::Two(Level::U);
const A: Target = Target::Two(Level::A);
const FOUR: Target = Target::Four(Flavour::Plain);

/// Every shipped profile that converts at a loss of the text's; `refuse-any-loss` takes none.
const WRITING: [&str; 6] = [
    "only-metadata-loss",
    "keep-everything",
    "no-data-loss",
    "state-every-loss",
    "as-shown",
    "at-least-a-scan",
];

const ROWS: [&str; 4] = [
    "fonts/to-unicode-present",
    "fonts/to-unicode-values-are-usable",
    "fonts/to-unicode-maps-every-shown-code",
    "fonts/non-symbolic-truetype-uses-a-standard-encoding",
];

/// A composite font of `target`'s showing codes 0x01, 0x30 and 0x31, mapped by the one range `range`.
fn counting(target: Target, range: &str) -> Vec<u8> {
    let base = Conforming {
        target,
        ..if target == FOUR {
            Conforming::default()
        } else {
            Conforming::part_two()
        }
    };
    let program = nameless_program();
    a_font_mapped(
        &[0x01, 0x30, 0x31],
        &[],
        &program,
        &[("", &ranges(range))],
        base,
    )
}

/// The plan of a profile whose four rows about characters are answered `answer`.
fn answering(answer: &str, target: Target) -> ArchivePlan {
    let rows = ROWS
        .iter()
        .map(|row| format!("[site.\"{row}\"]\n{answer}\n"))
        .collect::<Vec<_>>()
        .concat();
    let text = format!("[profile]\nname = \"counted\"\ntargets = [\"2u\"]\n{rows}");
    let config = pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(&text, target)
    }
}

fn history(output: &[u8]) -> String {
    String::from_utf8(document_packet(output)).expect("UTF-8")
}

/// Level U asks a character of every code shown (ISO 19005-2 section 6.2.11.7.2). Every shipped profile
/// that converts writes the one counted on to, and the report, the statement of losses and the file's own
/// history name the font and how many codes it is; `refuse-any-loss` stops and names the loss.
#[test]
fn at_level_u_the_character_counted_on_to_is_written_and_named() {
    let source = counting(U, "<0000> <01FF> <B2F0>");
    assert_eq!(text(&source), "\u{B2F1}\u{B320}\u{B321}");
    for profile in WRITING {
        let (report, output) = convert_with_plan(&source, &shipped(profile, U));
        let said = conversion(&report);
        let output = output.unwrap_or_else(|| panic!("{profile}: {}", said.render()));
        assert_eq!(holds(&output, U).verdict(), Verdict::Conforms, "{profile}");
        assert_eq!(text(&output), "\u{B2F1}\u{B320}\u{B321}", "{profile}");
        let [font] = said.unknown_characters.as_slice() else {
            panic!("{profile}, one font: {}", said.render());
        };
        assert_eq!(
            (font.font.as_str(), font.unknown, font.written, font.codes),
            ("Counted", 0, 2, 3),
            "{profile}"
        );
        assert!(said.losses().contains(Loss::CountedCharacter), "{profile}");
        assert!(!said.losses().contains(Loss::UnknownCharacter), "{profile}");
        assert!(
            said.render().contains(&font.describe()),
            "{}",
            said.render()
        );
        let history = history(&output);
        assert!(
            history.contains(&font.describe()) && history.contains("loss counted-character"),
            "{profile}: {history}"
        );
    }
    let (_, output, statement) = converted_with_statement(&source, U);
    let page = stated(&output, &statement);
    assert!(
        page.contains("counted-character")
            && page
                .replace(char::is_whitespace, "")
                .contains("2ofthe3codes"),
        "{page}"
    );

    let (report, output) = convert_with_plan(&source, &shipped("refuse-any-loss", U));
    assert!(output.is_none());
    assert_eq!(
        decision(&report, "fonts/to-unicode-maps-every-shown-code"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CountedCharacter),
            rewrite: Rewrite::ToUnicode,
        }
    );
}

/// The checker has not changed (`doc/questions/A2586`): in the source such a code has no character, and in
/// the archive it has the one a mapping states.
#[test]
fn a_range_past_its_last_byte_still_fails_level_u() {
    let source = counting(U, "<0000> <01FF> <B2F0>");
    let judged = holds(&source, U);
    assert_eq!(judged.verdict(), Verdict::Fails);
    assert_eq!(
        mapped(&source, &[0x01, 0x30]),
        [Some("\u{B2F1}".to_owned()), None]
    );
}

/// An operator who does not want this program's choice in the archive takes `unknown-character` alone, and
/// one who answers `stop` gets no archive.
#[test]
fn an_operator_can_refuse_it_or_take_the_unknown_character() {
    let source = counting(U, "<0000> <01FF> <B2F0>");
    let unknown = answering("try = [\"discard:unknown-character\"]", U);
    let (report, output) = convert_with_plan(&source, &unknown);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(text(&output), "\u{B2F1}\u{FFFD}\u{FFFD}");
    let [font] = conversion(&report).unknown_characters.as_slice() else {
        panic!("one font");
    };
    assert_eq!((font.unknown, font.counted, font.written), (2, 2, 0));

    let (_, output) = convert_with_plan(&source, &answering("remedy = \"stop\"", U));
    assert!(output.is_none());
    let both = answering("remedy = \"discard\"", U);
    let (_, output) = convert_with_plan(&source, &both);
    assert_eq!(text(&output.expect("written")), "\u{B2F1}\u{B320}\u{B321}");
}

/// At PDF/A-4 a map written again keeps the count itself and loses nothing (ADR 10278). A range that
/// reaches U+FEFF at the last code it defines leaves nothing to count on from (ADR 10279), and there the
/// characters are written: `FEF0 + 30` is U+FF20.
#[test]
fn at_part_four_the_character_is_written_only_where_the_count_cannot_be_kept() {
    let source = counting(FOUR, "<0000> <01FF> <FEF0>");
    assert_eq!(text(&source), "\u{FEF1}\u{FF20}\u{FF21}");
    for profile in WRITING {
        let (report, output) = convert_with_plan(&source, &shipped(profile, FOUR));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, FOUR).verdict(), Verdict::Conforms);
        assert_eq!(text(&output), "\u{FEF1}\u{FF20}\u{FF21}", "{profile}");
        let [font] = conversion(&report).unknown_characters.as_slice() else {
            panic!("{}", conversion(&report).render());
        };
        assert_eq!((font.unknown, font.written, font.left_out), (0, 2, false));
        assert!(history(&output).contains("loss counted-character"));
        // What the producer states of codes no page shows is there too.
        assert_eq!(mapped(&output, &[0x05]), [Some("\u{FEF5}".to_owned())]);
    }
    let (report, output) = convert_with_plan(&source, &shipped("refuse-any-loss", FOUR));
    assert!(output.is_none(), "{}", conversion(&report).render());
}

/// The map beside an encoding this conversion writes (ISO 19005-2 section 6.2.11.6). `<70> <8F> <00F0>`
/// defines 0x70 to 0x7F, and 0x80 counts on to U+0100. The font draws 0x21 and names nothing for it, so
/// that code is unknown, and the two losses are asked and said apart.
#[test]
fn beside_an_encoding_at_level_u_the_character_is_written() {
    let map =
        "1 beginbfrange\n<70> <8F> <00F0>\nendbfrange\n1 beginbfchar\n<21> <0041>\nendbfchar\n";
    let source = characters_of_a_given_encoding::mapped(U, map, &[0x21, 0x80]);
    for profile in WRITING {
        let (report, output) = convert_with_plan(&source, &shipped(profile, U));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, U).verdict(), Verdict::Conforms);
        assert_eq!(text(&output), "A\u{100}", "{profile}");
        assert!(
            conversion(&report)
                .losses()
                .contains(Loss::CountedCharacter)
        );
        assert!(
            !conversion(&report)
                .losses()
                .contains(Loss::UnknownCharacter)
        );
        assert!(history(&output).contains("loss counted-character"));
    }
    let map = "1 beginbfrange\n<70> <8F> <00F0>\nendbfrange\n";
    let source = characters_of_a_given_encoding::mapped(U, map, &[0x21, 0x80]);
    let (report, output) = convert_with_plan(&source, &shipped("as-shown", U));
    assert_eq!(text(&output.expect("written")), "\u{FFFD}\u{100}");
    let losses = conversion(&report).losses();
    assert!(losses.contains(Loss::CountedCharacter));
}

/// The text laid under a picture of the page, at every target that has one: the same character, whichever
/// fault made the page a picture.
#[test]
fn under_a_picture_the_character_counted_on_to_is_laid() {
    for target in [B, U, FOUR] {
        let mut source = counting(target, "<0000> <01FF> <B2F0>");
        let (colour, fault) = (b"/CS0 cs 0 sc ", b"1 2 Frobnic  ");
        let at = source
            .windows(colour.len())
            .position(|window| window == colour)
            .expect("the page's content");
        source.splice(at..at + colour.len(), *fault);
        let plan = shipped("at-least-a-scan", target);
        let (report, output) = convert_with_plan(&source, &plan);
        let said = conversion(&report);
        let output = output.unwrap_or_else(|| panic!("{target}: {}", said.render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let [page] = said.photographed.as_slice() else {
            panic!("{target}: {}", said.render());
        };
        assert_eq!(page.unnamed_codes, 0, "{target}");
        assert_eq!(page.counted_in, [("Counted".to_owned(), 2)], "{target}");
        let read: String = text(&output).split_whitespace().collect();
        assert_eq!(read, "\u{B2F1}\u{B320}\u{B321}", "{target}");
        assert!(said.losses().contains(Loss::CountedCharacter), "{target}");
        let named = "2 in Counted; loss counted-character";
        assert!(said.render().contains(named), "{}", said.render());
        assert!(history(&output).contains(named), "{target}");
    }
}

/// A font written again from its outlines states the character where its own map cannot keep the count.
#[test]
fn a_font_drawn_again_states_the_character_its_map_cannot_count_to() {
    for target in [B, FOUR] {
        let source = a_page(
            target,
            Font::Object,
            "Identity-H",
            "/DW 1000 /W [1 [667 900 667 365]]",
            "1 beginbfrange\n<0001> <0004> <FEFD>\nendbfrange",
            "<000100020004>",
        );
        let mut accepted = redrawing();
        accepted.authorise(Loss::CountedCharacter);
        let (report, output) = convert(&source, target, accepted);
        let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(text(&output), "\u{FEFD}\u{FEFE}\u{FF00}");
        let [font] = report.conversion.redrawn.fonts.as_slice() else {
            panic!("one font: {:?}", report.conversion.redrawn);
        };
        assert_eq!((font.counted, font.counted_written), (0, 1));
        assert!(font.readings.contains(Loss::CountedCharacter));
        assert!(history(&output).contains("given the character this viewer counted on to"));
    }
}

/// The same font at Level U, whose every code needs a character.
#[test]
fn a_font_drawn_again_at_level_u_reads_as_the_source_does() {
    let source = a_page(
        U,
        Font::Object,
        "Identity-H",
        "/DW 1000 /W [1 [667 900 667 365]]",
        "2 beginbfrange\n<0001> <0002> <0041>\n<0003> <0004> <AEFF>\nendbfrange",
        "<0001000200030004>",
    );
    let mut accepted = redrawing();
    accepted.authorise(Loss::CountedCharacter);
    let (report, output) = convert(&source, U, accepted);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, U).verdict(), Verdict::Conforms);
    assert_eq!(text(&output), "AB\u{AEFF}\u{AF00}");
    assert!(report.conversion.losses().contains(Loss::CountedCharacter));
}

/// A count into a Private Use Area would ask an `/ActualText` of the page at Level A (ISO 19005-2 section
/// 6.2.11.7.3), so there the code is unknown as any private value of this converter's is (ADR 10220).
#[test]
fn a_private_value_counted_on_to_is_not_written_at_level_a() {
    let source = counting(U, "<0000> <01FF> <E0F0>");
    assert_eq!(text(&source), "\u{E0F1}\u{E120}\u{E121}");
    let (_, output) = convert_with_plan(&source, &shipped("as-shown", U));
    assert_eq!(text(&output.expect("written")), "\u{E0F1}\u{E120}\u{E121}");
    let (report, output) = convert_with_plan(&source, &shipped("as-shown", A));
    if let Some(output) = output {
        assert!(!text(&output).contains('\u{E120}'), "{}", text(&output));
    }
    assert!(
        !conversion(&report)
            .losses()
            .contains(Loss::CountedCharacter)
    );
}
