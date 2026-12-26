//! ISO 19005-2 and ISO 19005-4 section 6.2.3: a destination profile this reader draws through and
//! neither part admits becomes the page's default colour space, or is replaced at the loss
//! `destination-profile-replaced` (`doc/questions/A2659`, `doc/adr/9816`).
//!
//! The profile under test is the shipped sRGB one with its red and green colorant tags exchanged,
//! so that a page drawn through it and a page drawn through sRGB are not the same page. ISO 32000-2
//! §8.6.5.5's Table 67 admits its class `scnr` in an `ICCBased` colour space and no class `xxxx`.

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::SHIPPED;

const ROW: &str = "graphics/destination-profile-class-and-colour-space";
const LOST: Losses = Losses::one(Loss::DestinationProfileReplaced);

/// The exchanged profile, of device class `class`.
pub(super) fn exchanged(class: [u8; 4]) -> Vec<u8> {
    let mut profile = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the shipped profile is in the tree");
    profile[12..16].copy_from_slice(&class);
    // ICC.1 section 7.3: the tag count at byte 128, then twelve bytes a tag, its signature first.
    let count = u32::from_be_bytes(profile[128..132].try_into().expect("four bytes"));
    for tag in profile[132..]
        .as_chunks_mut::<12>()
        .0
        .iter_mut()
        .take(usize::try_from(count).expect("a tag count"))
    {
        let exchanged = match &tag[..4] {
            b"rXYZ" => b"gXYZ",
            b"gXYZ" => b"rXYZ",
            _ => continue,
        };
        tag[..4].copy_from_slice(exchanged);
    }
    profile
}

/// [`an_output_intent_over`] a three-component `profile` with a packet of its own.
pub(super) fn an_intent_over(profile: &[u8], metadata: Packet) -> Vec<u8> {
    Conforming {
        catalog: INTENT.to_owned(),
        binary_objects: vec![stream("/N 3", profile)],
        contents: Some((String::new(), b"0 0.4 0.6 rg 10 10 50 50 re f".to_vec())),
        metadata,
        ..Conforming::part_two()
    }
    .build()
}

const INTENT: &str = "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
                      /OutputConditionIdentifier (Producer's own) /DestOutputProfile 6 0 R >>]";

/// The assumed inks' profile as a scanner's, over a page of `DeviceCMYK` marks painted with
/// overprinting on under overprint mode 1, in a page group blending in `group`.
fn a_scanners_inks_under_mode_one(group: &str) -> Vec<u8> {
    let mut profile = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/quorra-assumed-inks.icc"
    ))
    .expect("the shipped profile is in the tree");
    profile[12..16].copy_from_slice(b"scnr");
    Conforming {
        catalog: INTENT.to_owned(),
        page: group.to_owned(),
        resources: "/ExtGState << /G0 7 0 R >>".to_owned(),
        binary_objects: vec![
            stream("/N 4", &profile),
            b"<< /Type /ExtGState /OP true /op true /OPM 1 >>".to_vec(),
        ],
        contents: Some((
            String::new(),
            b"/G0 gs 0.4 0.2 0 0 k 10 10 50 50 re f 0 0 0.6 0 k 20 20 50 50 re f".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build()
}

/// ISO 19005-2 section 6.2.4.2 forbids overprint mode 1 for an `ICCBased` CMYK mark painted with
/// overprinting on, which is what a `DefaultCMYK` makes of each mark here: the mode is written 0
/// beside it at the loss `overprint-mode`, and no output is left for its own check to refuse.
#[test]
fn a_profile_moved_to_default_cmyk_takes_the_overprint_mode_with_it() {
    let source = a_scanners_inks_under_mode_one("");
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "an unauthorised loss writes no file");
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::OverprintMode),
            rewrite: Rewrite::DestinationProfileReplaced
        }
    );
    let authorised = Authorisations {
        overprint_mode: true,
        destination_profile_replaced: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        conversion(&report).losses(),
        Losses::one(Loss::OverprintMode)
    );
    let text = String::from_utf8_lossy(&output).into_owned();
    assert!(
        text.contains("DefaultCMYK of every page"),
        "the history names the default"
    );
    assert!(text.contains("had /OPM 1 written 0"), "and the mode");
    assert_drawn_within(&drawn(&source), &drawn(&output), 1.0 / 255.0);
}

/// Where the replacement alone is authorised it is what converts the file, and the producer's
/// overprint mode stays; where the window composites by the mode, no default can take its place.
#[test]
fn a_profile_that_cannot_take_the_mode_with_it_is_replaced_alone() {
    let target = Target::Two(Level::B);
    let replaced = Authorisations {
        destination_profile_replaced: true,
        ..Authorisations::default()
    };
    let both = Authorisations {
        overprint_mode: true,
        ..replaced
    };
    let blended = "/Group << /Type /Group /S /Transparency /CS /DeviceCMYK >>";
    for (group, authorised) in [("", replaced), (blended, both)] {
        let source = a_scanners_inks_under_mode_one(group);
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{group}: {}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{group}: {}",
            held.render()
        );
        assert_eq!(conversion(&report).losses(), LOST, "{group}");
        assert!(
            String::from_utf8_lossy(&output).contains("/OPM 1"),
            "{group}"
        );
    }
}

/// The `/DefaultRGB` of the one page of `bytes`, resolved.
fn default_rgb(bytes: &[u8]) -> Option<Vec<u8>> {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let resources = document.get_key(&page.dict, "Resources");
    let spaces = document.get_key(resources.as_dict()?, "ColorSpace");
    let space = document.get_key(spaces.as_dict()?, "DefaultRGB");
    let pdf_syntax::Object::Stream(profile) = document.resolve(space.as_array()?.get(1)?) else {
        return None;
    };
    document
        .decoded_stream_data(&profile)
        .map(|data| data.to_vec())
}

#[test]
fn a_scanners_profile_becomes_the_default_colour_space_and_no_colour_moves() {
    let profile = exchanged(*b"scnr");
    let source = an_output_intent_over(&profile, 3);
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, ROW),
                Decision::Stated {
                    rewrite: Rewrite::DestinationProfileReplaced,
                    ..
                }
            ),
            "{:?}",
            decision(&report, ROW)
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_eq!(default_rgb(&output), Some(profile.clone()));
        assert_drawn_within(&drawn(&source), &drawn(&output), 1.0 / 255.0);
        let rejected = conversion(&report)
            .rejected_destination
            .clone()
            .expect("the report names it");
        assert!(rejected.contains("'scnr'"), "{rejected}");
        assert!(rejected.contains("DefaultRGB"), "{rejected}");
        assert!(
            String::from_utf8_lossy(&output).contains("DefaultRGB of every page"),
            "the file's history names it"
        );
    }
}

#[test]
fn a_profile_of_no_class_icc_defines_is_replaced_at_a_loss() {
    let source = an_output_intent_over(&exchanged(*b"xxxx"), 3);
    let (report, output) = to_part_two(&source);
    assert!(output.is_none(), "an unauthorised loss writes no file");
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: LOST,
            rewrite: Rewrite::DestinationProfileReplaced
        }
    );
    let authorised = Authorisations {
        destination_profile_replaced: true,
        ..Authorisations::default()
    };
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(default_rgb(&output), None);
    assert!(conversion(&report).attached.is_empty(), "part 2 holds none");
    assert!(
        conversion(&report)
            .losses()
            .contains(Loss::DestinationProfileReplaced)
    );
}

/// PDF/A-4e holds a file unchanged (ISO 19005-4 Annex B), so the profile stays in the archive
/// where the document states the date ISO 32000-2 §7.11.4.1's Table 45 requires of such a file.
/// Where it states none the profile is not filed, and the document converts all the same.
#[test]
fn the_replaced_profile_is_filed_where_the_target_holds_a_file() {
    for (info, filed) in [(Some("/ModDate (D:20260101000000Z)"), true), (None, false)] {
        let source = Conforming {
            catalog: INTENT.to_owned(),
            binary_objects: vec![stream("/N 3", &exchanged(*b"xxxx"))],
            contents: Some((String::new(), b"0 0.4 0.6 rg 10 10 50 50 re f".to_vec())),
            info: info.map(str::to_owned),
            ..Conforming::part_two()
        }
        .build();
        let target = Target::Four(Flavour::E);
        let authorised = Authorisations {
            destination_profile_replaced: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let attached: Vec<&str> = conversion(&report)
            .attached
            .iter()
            .map(|row| row.name.as_str())
            .collect();
        let expected: &[&str] = if filed {
            &["rejected-destination-profile.icc"]
        } else {
            &[]
        };
        assert_eq!(attached, expected, "{info:?}");
    }
}

/// ISO 32000-2 §14.13.2 dates an associated file by "the latest modification date of the source
/// file". The source of the profile is the document: its own date is written where it states one,
/// and where it states none, the file system's word for when it was last written, which the file's
/// history then says it is (ADR 10225).
#[test]
fn a_file_of_a_document_without_a_date_is_dated_by_the_file_system() {
    let written = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let target = Target::Four(Flavour::E);
    for (info, date, by_the_file_system) in [
        (None, "D:20231114221320Z", true),
        (
            Some("/ModDate (D:20260101000000Z)"),
            "D:20260101000000Z",
            false,
        ),
    ] {
        let source = Conforming {
            catalog: INTENT.to_owned(),
            binary_objects: vec![stream("/N 3", &exchanged(*b"xxxx"))],
            contents: Some((String::new(), b"0 0.4 0.6 rg 10 10 50 50 re f".to_vec())),
            info: info.map(str::to_owned),
            ..Conforming::part_two()
        }
        .build();
        let plan = ArchivePlan {
            authorised: Authorisations {
                destination_profile_replaced: true,
                ..Authorisations::default()
            },
            source_modified: Some(written),
            ..plan_from("[profile]\nname = \"dated\"\n", target)
        };
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let [row] = conversion(&report).attached.as_slice() else {
            panic!("one file: {:?}", conversion(&report).attached);
        };
        assert_eq!(row.dated_by_the_file_system.is_some(), by_the_file_system);
        assert_eq!(
            String::from_utf8_lossy(&document_packet(&output))
                .contains("when the file system says the source was last written"),
            by_the_file_system
        );
        let archive = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let dates: Vec<pdf_syntax::Date> = (1..archive.xref().past_every_stated_number())
            .filter_map(|number| {
                let object = archive.get(ObjectId::new(number, 0));
                let params = archive.get_key(&object.as_stream()?.dict, "Params");
                let date = archive.get_key(params.as_dict()?, "ModDate");
                pdf_syntax::Date::parse(&String::from_utf8_lossy(date.as_string()?))
            })
            .collect();
        assert_eq!(dates, [pdf_syntax::Date::parse(date).expect("a date")]);
    }
}

/// The same profile over a page that draws no device colour moves nothing, so it costs nothing.
#[test]
fn a_profile_no_page_draws_through_is_replaced_at_no_loss() {
    let source = Conforming {
        catalog: INTENT.to_owned(),
        binary_objects: vec![stream("/N 3", &exchanged(*b"xxxx"))],
        contents: Some((String::new(), b"q Q".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    assert!(
        matches!(decision(&report, ROW), Decision::Stated { .. }),
        "{:?}",
        decision(&report, ROW)
    );
    assert!(output.is_some());
}

#[test]
fn each_shipped_profile_answers_as_the_owner_gave() {
    let target = Target::Two(Level::B);
    for shipped in SHIPPED {
        let config = Configuration::read(shipped.text, target).expect("it reads");
        let plan = ArchivePlan {
            authorised: config.everywhere(),
            stopped: config.stopped(target),
            ..plan_from(shipped.text, target)
        };
        for (class, converts) in [
            (*b"scnr", true),
            (
                *b"xxxx",
                ["as-shown", "at-least-a-scan", "state-every-loss"].contains(&shipped.name),
            ),
        ] {
            let source = an_output_intent_over(&exchanged(class), 3);
            let (report, output) = convert_with_plan(&source, &plan);
            assert_eq!(
                output.is_some(),
                converts,
                "{} {}: {}",
                shipped.name,
                class.escape_ascii(),
                conversion(&report).render()
            );
        }
    }
}
