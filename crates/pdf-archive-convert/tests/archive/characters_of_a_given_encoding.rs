//! An encoding this conversion gives a font names no character the file does not state (ADR 10272).
//!
//! ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 ask one of two predefined encodings
//! of a nonsymbolic `TrueType` font. ISO 32000-2 §9.10.2 reads a font's text by the names of such an
//! encoding where the font has no `/ToUnicode` that maps the code, so the encoding says more than
//! which glyph a code selects.

use pdf_syntax::{Document, Limits};

use super::annotation_flags::shipped;
use super::redrawn::{
    Subset, a_whole_subset_numbered_from_0x21, stated_by_the_archive, the_same_marks,
};
use super::{
    Authorisations, Converted, Flavour, Level, Rewrite, Target, Verdict, a_truetype_font,
    conversion, convert, convert_with_plan, decision, font_resource, holds,
};

const ROW: &str = "fonts/non-symbolic-truetype-uses-a-standard-encoding";

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A nonsymbolic subset with no `/Encoding`, whose codes reach their glyphs by a (1, 0) `cmap`.
const NOTHING_STATED: Subset<'static> = Subset {
    flags: 32,
    encoding: "",
    carries_map: false,
    mapped: "",
};

/// `source` converted, its marks unchanged and its font given the encoding the row asks for.
fn given_an_encoding(source: &[u8], target: Target) -> (Converted, Vec<u8>) {
    let (report, output) = convert(source, target, Authorisations::default());
    assert_eq!(
        decision(&report, ROW).rewrite(),
        Some(Rewrite::StandardTrueTypeEncoding),
        "{target}"
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    the_same_marks(source, &output);
    (report, output)
}

/// Codes 0x21 and 0x22 draw `A` and `B` here and nothing in the file says so. Under
/// `WinAnsiEncoding` alone they would read as `!` and `"`. The map beside it says that they are
/// unknown, and the report says how many.
#[test]
fn codes_the_file_names_no_character_for_read_as_unknown_beside_the_encoding() {
    for target in TARGETS {
        let source = a_whole_subset_numbered_from_0x21(target, &NOTHING_STATED, 1, None);
        let (report, output) = given_an_encoding(&source, target);
        assert_eq!(
            stated_by_the_archive(&output),
            [Some('\u{FFFD}'); 2],
            "{target}"
        );
        let said = &conversion(&report).restated_font_maps;
        assert!(
            matches!(said.as_slice(), [line] if line.contains("ABCDEF+Mystery")
                && line.contains("of the 2 codes shown, 2 read as unknown")),
            "{target}: {said:?}"
        );
    }
}

/// A map of the producer's that names one of the two codes, and one no page shows, keeps both, and
/// the encoding does not speak for the code it leaves out.
#[test]
fn what_the_producers_map_says_is_kept_beside_the_encoding() {
    for target in TARGETS {
        let source = a_whole_subset_numbered_from_0x21(
            target,
            &Subset {
                carries_map: true,
                mapped: "2 beginbfchar\n<21> <0041>\n<30> <0042>\nendbfchar\n",
                ..NOTHING_STATED
            },
            1,
            None,
        );
        let (_, output) = given_an_encoding(&source, target);
        assert_eq!(
            stated_by_the_archive(&output),
            [Some('A'), Some('\u{FFFD}')],
            "{target}"
        );
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let map = pdf_font::to_unicode(&held, &font_resource(&held));
        assert_eq!(map.char_for(0x30), Some('B'), "{target}");
    }
}

/// Where the encoding names what the file states already, nothing is written beside it: the program
/// here is the whole face, whose `post` table and Unicode `cmap` name the letter.
#[test]
fn an_encoding_that_says_what_the_file_says_stands_alone() {
    let source = a_truetype_font("32", "", Some("A"));
    let (report, output) = given_an_encoding(&source, TARGETS[0]);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    assert!(font.get("Encoding").is_some());
    assert!(font.get("ToUnicode").is_none());
    assert_eq!(conversion(&report).restated_font_maps, Vec::<String>::new());
}

/// ISO 19005-2 section 6.2.11.7.2 exempts a nonsymbolic `TrueType` font at Level U, whatever its
/// codes mean. The encoding says no more there than the file did, and nothing the file held is lost,
/// so the profile that refuses every loss converts it.
#[test]
fn at_level_u_the_encoding_states_no_character_either() {
    let target = Target::Two(Level::U);
    let source = a_whole_subset_numbered_from_0x21(target, &NOTHING_STATED, 1, None);
    for profile in ["as-shown", "refuse-any-loss"] {
        let (report, output) = convert_with_plan(&source, &shipped(profile, target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            stated_by_the_archive(&output),
            [Some('\u{FFFD}'); 2],
            "{profile}"
        );
        the_same_marks(&source, &output);
    }
}

/// A font whose `cmap` is restated is made symbolic and loses its encoding, so no map answers for
/// one: at Level B the archive states nothing of its characters, as the source does.
#[test]
fn a_font_made_symbolic_is_given_no_map_for_an_encoding_it_has_not() {
    let target = TARGETS[0];
    let source = a_whole_subset_numbered_from_0x21(target, &NOTHING_STATED, 3, None);
    let (report, output) = given_an_encoding(&source, target);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    assert!(font.get("Encoding").is_none());
    assert!(font.get("ToUnicode").is_none());
    assert_eq!(conversion(&report).restated_font_maps, Vec::<String>::new());
}

/// A private-use value the program's names give is nobody's character. ISO 19005-2 section
/// 6.2.11.7.3 asks a replacement text of each at Level A, which this file has not, so there the code
/// reads as unknown. At Level B it is what the file states.
#[test]
fn a_private_use_name_is_written_at_level_b_and_not_at_level_a() {
    for (level, read) in [(Level::B, '\u{E001}'), (Level::A, '\u{FFFD}')] {
        let target = Target::Two(level);
        let source = a_whole_subset_numbered_from_0x21(
            target,
            &NOTHING_STATED,
            1,
            Some(["uniE001", "uniE002"]),
        );
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(stated_by_the_archive(&output)[0], Some(read), "{target}");
    }
}
