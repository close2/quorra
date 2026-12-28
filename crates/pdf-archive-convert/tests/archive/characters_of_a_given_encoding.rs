//! An encoding this conversion gives a font names no character the file does not state (ADR 10272).
//!
//! ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 ask one of two predefined encodings
//! of a nonsymbolic `TrueType` font. ISO 32000-2 §9.10.2 reads a font's text by the names of such an
//! encoding where the font has no `/ToUnicode` that maps the code, so the encoding says more than
//! which glyph a code selects.

use pdf_syntax::{Document, Limits};

use super::annotation_flags::shipped;
use super::redrawn::{
    Subset, a_nameless_subset_showing, a_whole_subset_and_objects,
    a_whole_subset_numbered_from_0x21, interpreted, stated_by_the_archive, the_same_marks,
};
use super::{
    Authorisations, Converted, Decision, Flavour, Level, Loss, Losses, Rewrite, Target, Verdict,
    a_truetype_font, conversion, convert, convert_with_plan, decision, font_resource, holds,
    to_unicode_chain,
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

/// What the archive's `/ToUnicode` states of each of `codes`.
fn stated(output: &[u8], codes: &[u8]) -> Vec<Option<char>> {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let map = pdf_font::to_unicode(&held, &font_resource(&held));
    codes
        .iter()
        .map(|code| map.char_for(u32::from(*code)))
        .collect()
}

/// A nonsymbolic subset with no `/Encoding` and the map `mapped`, showing `codes`.
pub(super) fn mapped(target: Target, mapped: &str, codes: &[u8]) -> Vec<u8> {
    let subset = Subset {
        carries_map: true,
        mapped,
        ..NOTHING_STATED
    };
    a_nameless_subset_showing(target, &subset, codes)
}

/// The range defines codes 0x01 to 0x10 (ISO 32000-2 §9.10.3) and this reader counts on for 0x11, which
/// neither encoding names. The map beside the encoding leaves the code undefined and keeps the count,
/// so it reads as it did; 0x21, which the encoding names and the file does not, is unknown.
#[test]
fn a_count_for_a_code_the_encoding_does_not_name_goes_on_beside_it() {
    for target in TARGETS {
        let source = mapped(
            target,
            "1 beginbfrange\n<01> <1F> <00F0>\nendbfrange\n",
            &[0x11, 0x21],
        );
        assert_eq!(
            interpreted(&source).1,
            "\u{100}!",
            "the source, by its own count and guess"
        );
        let (report, output) = given_an_encoding(&source, target);
        assert_eq!(interpreted(&output).1, "\u{100}\u{FFFD}", "{target}");
        assert_eq!(stated(&output, &[0x11, 0x10]), [None, Some('\u{FF}')]);
        assert_eq!(conversion(&report).unknown_characters, [], "{target}");
    }
}

/// Code 0x80 is past the last one the range defines, and the encoding that keeps its glyph names it.
/// §9.10.2 has the name answer before any count of a reader's, so the encoding would cost the
/// character. The font is made symbolic instead: it states no encoding, and its map stays as it was.
#[test]
fn a_font_whose_counted_code_the_encoding_names_is_made_symbolic_and_reads_alike() {
    for target in TARGETS {
        let source = mapped(
            target,
            "1 beginbfrange\n<70> <8F> <00F0>\nendbfrange\n",
            &[0x21, 0x80],
        );
        assert_eq!(interpreted(&source).1, "!\u{100}");
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        the_same_marks(&source, &output);
        assert_eq!(interpreted(&output).1, "!\u{100}", "{target}");
        assert_eq!(stated(&output, &[0x21, 0x80]), [None, None], "{target}");
        assert_eq!(
            decision(&report, ROW).rewrite(),
            Some(Rewrite::TrueTypeCmapRestated),
            "{target}"
        );
        assert_eq!(conversion(&report).unknown_characters, []);
    }
}

/// At Level U a symbolic font owes a character for every code shown, so the font cannot be made one
/// there. The counted character is then lost: the loss is asked, and said with the font and the count.
#[test]
fn at_level_u_a_counted_code_the_encoding_names_is_a_loss_that_is_said() {
    let target = Target::Two(Level::U);
    let source = mapped(
        target,
        "1 beginbfrange\n<70> <8F> <00F0>\nendbfrange\n",
        &[0x21, 0x80],
    );
    let rewrite = Rewrite::StandardTrueTypeEncoding;
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CountedCharacter),
            rewrite
        }
    );
    assert!(output.is_none());

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(stated(&output, &[0x21, 0x80]), [Some('\u{FFFD}'); 2]);
    let said = conversion(&report);
    let [font] = said.unknown_characters.as_slice() else {
        panic!("one font: {}", said.render());
    };
    assert_eq!((font.unknown, font.counted, font.codes), (1, 1, 2));
    assert!(!font.left_out);
    assert!(
        said.render().contains(&font.describe()),
        "{}",
        said.render()
    );
}

/// A map with a placeholder is written again at PDF/A-4, and the same font is given an encoding. The
/// codes the map leaves out are not left for the encoding to name (finding 3344-C01), and a count it
/// keeps is still read.
#[test]
fn the_encoding_names_no_code_a_map_written_again_leaves_out() {
    let target = TARGETS[1];
    let source = mapped(
        target,
        "2 beginbfchar\n<21> <0041>\n<23> <0000>\nendbfchar\n",
        &[0x21, 0x22, 0x23],
    );
    let (_, output) = given_an_encoding(&source, target);
    assert_eq!(
        stated(&output, &[0x21, 0x22, 0x23]),
        [Some('A'), Some('\u{FFFD}'), Some('\u{FFFD}')]
    );
    assert_eq!(interpreted(&output).1, "A\u{FFFD}\u{FFFD}");

    let source = mapped(
        target,
        "1 beginbfchar\n<01> <0000>\nendbfchar\n1 beginbfrange\n<70> <8F> <00F0>\nendbfrange\n",
        &[0x01, 0x80],
    );
    assert_eq!(interpreted(&source).1, "\0\u{100}");
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        interpreted(&output).1.ends_with('\u{100}'),
        "{:?}",
        interpreted(&output).1
    );
    assert_eq!(conversion(&report).unknown_characters, []);
}

/// At Level U that font is symbolic too, because no predefined encoding names code 0x11, and a symbolic
/// font owes a character for each code shown.
#[test]
fn at_level_u_a_counted_code_no_encoding_names_is_a_loss_that_is_said() {
    let target = Target::Two(Level::U);
    let source = mapped(
        target,
        "1 beginbfrange\n<01> <1F> <00F0>\nendbfrange\n",
        &[0x11, 0x21],
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, ROW),
        Decision::Unauthorised { losses, .. } if losses.contains(Loss::CountedCharacter)
    ));
    let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(interpreted(&output).1, "\u{100}\u{FFFD}");
    assert_eq!(stated(&output, &[0x10]), [Some('\u{FF}')]);
    let [font] = conversion(&report).unknown_characters.as_slice() else {
        panic!("{:?}", conversion(&report).unknown_characters);
    };
    assert_eq!((font.unknown, font.written, font.codes), (0, 1, 2));
}

/// A symbolic font states no `/Encoding` (ISO 19005-2 section 6.2.11.6), and neither does one whose
/// `cmap` is restated. The encoding taken away named its characters by §9.10.2's second method, which no
/// loss covers, so a `/ToUnicode` says them at every part and level, beside what the producer's own said.
#[test]
fn the_characters_a_removed_encoding_named_are_kept_in_a_map() {
    let named = Subset {
        flags: 4,
        encoding: "/Encoding << /Type /Encoding /Differences [33 /Euro /Lslash] >>",
        carries_map: false,
        mapped: "",
    };
    let beside_a_map = Subset {
        carries_map: true,
        mapped: "1 beginbfchar\n<21> <0041>\nendbfchar\n",
        ..named
    };
    for target in [TARGETS[0], TARGETS[1], Target::Two(Level::U)] {
        for (platform, flags) in [(1, 4), (3, 4), (3, 32)] {
            for (subset, read) in [(&named, "\u{20AC}\u{141}"), (&beside_a_map, "A\u{141}")] {
                let subset = Subset { flags, ..*subset };
                let source = a_whole_subset_numbered_from_0x21(target, &subset, platform, None);
                assert_eq!(interpreted(&source).1, read, "the source");
                let (report, output) = convert(&source, target, Authorisations::default());
                let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
                let held = Document::open_with_limits(output.clone(), Limits::DEFAULT);
                let font = font_resource(&held.expect("it opens"));
                assert!(
                    font.get("Encoding").is_none(),
                    "{target} {platform} {flags}"
                );
                assert_eq!(interpreted(&output).1, read, "{target} {platform} {flags}");
                the_same_marks(&source, &output);
            }
        }
    }
}

/// The names a removed encoding gave go in beside whatever of the font's own map this reader read. An
/// entry it could not read costs the loss `font-maps-as-read` and nothing of the encoding's; a count
/// that reaches past what a character may be costs the codes it has none for and no other; and a map
/// past this reader's bound keeps every entry it states.
#[test]
fn the_characters_a_removed_encoding_named_are_kept_beside_a_map_not_kept_whole() {
    let unread = "2 beginbfchar\n<21> <0041>\n<30> <D800>\nendbfchar\n";
    let counting = "1 beginbfrange\n<80> <9F> <FEF0>\nendbfrange\n";
    let past_the_bound = format!(
        "1 beginbfchar\n<21> <0041>\nendbfchar\n{}1 beginbfchar\n<31> <0031>\nendbfchar\n",
        "1 beginbfrange\n<30> <30> <0030>\nendbfrange\n".repeat((1 << 14) + 1)
    );
    for target in TARGETS {
        for (mapped, profile, read) in [
            (unread, "as-shown", "A\u{141}"),
            (counting, "refuse-any-loss", "\u{20AC}\u{141}"),
            (past_the_bound.as_str(), "refuse-any-loss", "A\u{141}"),
        ] {
            let subset = Subset {
                flags: 4,
                encoding: "/Encoding << /Type /Encoding /Differences [33 /Euro /Lslash] >>",
                carries_map: true,
                mapped,
            };
            let source = a_whole_subset_numbered_from_0x21(target, &subset, 1, None);
            assert_eq!(interpreted(&source).1, read, "the source");
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
            let held = Document::open_with_limits(output.clone(), Limits::DEFAULT);
            let held = held.expect("it opens");
            let font = font_resource(&held);
            assert!(font.get("Encoding").is_none(), "{target} {profile}");
            assert_eq!(interpreted(&output).1, read, "{target} {profile}");
            the_same_marks(&source, &output);
            if mapped == past_the_bound {
                let map = held.get_key(&font, "ToUnicode");
                let map = map.as_stream().expect("a map");
                let map = held.decoded_stream_data(map).expect("it decodes");
                assert!(
                    map.windows(11).any(|bytes| bytes == b"<31> <0031>"),
                    "the entry this reader did not come to is in the archive"
                );
            }
        }
    }
}

/// What a map past the depth this reader follows says of a code is the file's word for it, and comes
/// before the name of the encoding taken away (ISO 32000-2 §9.10.2): an entry written into the first map
/// of the chain answers before every map it is based on, so it is that word that is written.
#[test]
fn a_character_named_past_the_depth_of_the_chain_is_kept_over_the_encodings() {
    let named = Subset {
        flags: 4,
        encoding: "/Encoding << /Type /Encoding /Differences [33 /A /Lslash] >> /ToUnicode 11 0 R",
        carries_map: false,
        mapped: "",
    };
    for (deep, target) in [5_usize, 10]
        .into_iter()
        .flat_map(|deep| TARGETS.map(|target| (deep, target)))
    {
        let mut maps = vec!["<30> <0030>"; deep];
        maps.push("<21> <0042>");
        let chain = to_unicode_chain("<00> <FF>", &maps, 11);
        let source = a_whole_subset_and_objects(target, &named, 1, None, chain);
        assert_eq!(
            interpreted(&source).1,
            "A\u{141}",
            "what this reader comes to"
        );
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(interpreted(&output).1, "B\u{141}", "{target} {deep}");
        the_same_marks(&source, &output);
    }
}

/// A producer's map of which this reader reads a part, for an entry that is no entry, for the depth it
/// follows a chain to or for the ranges it reads, is no reason to refuse a font its encoding. What it
/// states stays, and a code shown that nothing states a character for is said to be unknown, beside what
/// was not read.
#[test]
fn a_map_not_read_whole_goes_in_beside_the_encoding() {
    let many = format!(
        "1 beginbfchar\n<21> <0041>\nendbfchar\n{}",
        "1 beginbfrange\n<30> <30> <0030>\nendbfrange\n".repeat((1 << 14) + 1)
    );
    for target in TARGETS {
        for (at, map) in [
            "2 beginbfchar\n<21> <0041>\n<30> <D800>\nendbfchar\n",
            many.as_str(),
        ]
        .into_iter()
        .enumerate()
        {
            let source = mapped(target, map, &[0x21, 0x22]);
            let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
            let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(interpreted(&output).1, "A\u{FFFD}", "{target}, map {at}");
            assert_eq!(conversion(&report).unknown_characters, []);
        }
    }
}

/// A map with an entry this reader could not read is written as read, and a count it holds goes on
/// beside the encoding from there: the loss of the unread entry is the caller's, and no other is taken.
#[test]
fn a_damaged_map_beside_an_encoding_keeps_its_count() {
    let target = TARGETS[0];
    let source = mapped(
        target,
        "1 beginbfchar\n<30> <D800>\nendbfchar\n1 beginbfrange\n<01> <1F> <00F0>\nendbfrange\n",
        &[0x11, 0x21],
    );
    let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(interpreted(&output).1, "\u{100}\u{FFFD}");
    assert_eq!(conversion(&report).unknown_characters, []);
}
