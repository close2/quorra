//! `archive_damaged_destination`: a destination profile of a class ISO 19005-2 section 6.2.3 does not
//! admit, that this reader cannot read (ADRs 10479, 10527, 10528).
//!
//! The page was then drawn as though the file stated no output intent, so what the converter writes
//! in the profile's place is what a file without one is given: the shipped sRGB profile for grey,
//! and for CMYK that of the inks this renderer assumes. A profile the operator supplies states
//! colours of its own, and those of its family move.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot be converted, and a requirement the converter was \
              expected to decide about and did not, must both fail loudly"
)]

#[path = "archive/shared.rs"]
#[expect(
    dead_code,
    reason = "the archive suite's fixture builder, of which these tests use the document and the \
              verdict alone"
)]
mod shared;
use shared::{Conforming, holds, plan_from, stream};

use pdf_archive::{Level, Target, Verdict};
use pdf_archive_convert::{ArchivePlan, Authorisations, Decision, Rewrite};
use pdf_render::Rasterizer as _;
use pdf_syntax::Document;
use pdf_transform::{Budget, MemorySinks, Policy, Source};

const TARGET: Target = Target::Two(Level::B);

const ROW: &str = "graphics/destination-profile-class-and-colour-space";

/// A scanner's profile over `space` that states a white and no table or curve: ICC.1:2022 clause
/// 8.2 asks one of an input profile, and without it the profile states no colour.
fn without_a_transform(space: [u8; 4]) -> Vec<u8> {
    let mut out = vec![0u8; 128];
    out[8] = 2;
    out[12..16].copy_from_slice(b"scnr");
    out[16..20].copy_from_slice(&space);
    out[20..24].copy_from_slice(b"XYZ ");
    out[36..40].copy_from_slice(b"acsp");
    // One tag, its twelve bytes in the table, then its twenty.
    out.extend(1u32.to_be_bytes());
    out.extend(b"wtpt");
    out.extend(144u32.to_be_bytes());
    out.extend(20u32.to_be_bytes());
    out.extend(b"XYZ \0\0\0\0");
    for value in [0xF6D6u32, 0x1_0000, 0xD32D] {
        out.extend(value.to_be_bytes());
    }
    let size = u32::try_from(out.len()).expect("a small profile");
    out[..4].copy_from_slice(&size.to_be_bytes());
    out
}

/// A part 2 page of `paint` under an output intent over that profile.
fn under(space: [u8; 4], n: u8, paint: &str) -> Vec<u8> {
    under_bytes(&format!("/N {n}"), &without_a_transform(space), paint)
}

/// A part 2 page of `paint` under an output intent whose profile stream states `entries` over
/// `data`.
fn under_bytes(entries: &str, data: &[u8], paint: &str) -> Vec<u8> {
    Conforming {
        catalog: "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
                  /OutputConditionIdentifier (Producer's own) /DestOutputProfile 6 0 R >>]"
            .to_owned(),
        binary_objects: vec![stream(entries, data)],
        contents: Some((
            String::new(),
            format!("{paint} 10 10 50 50 re f").into_bytes(),
        )),
        ..Conforming::part_two()
    }
    .build()
}

/// Converts, answering the class row's decision and the output.
fn converted(source: &[u8], replaced: bool) -> (Decision, Option<Vec<u8>>) {
    let (decision, _, output) = converted_with(source, replaced, None);
    (decision, output)
}

/// The same with the operator's own output intent profile, answering what the report says of the
/// rejected one too.
fn converted_with(
    source: &[u8],
    replaced: bool,
    supplied: Option<Vec<u8>>,
) -> (Decision, Option<String>, Option<Vec<u8>>) {
    let plan = ArchivePlan {
        profile: supplied.map(std::sync::Arc::from),
        authorised: Authorisations {
            destination_profile_replaced: replaced,
            ..Authorisations::default()
        },
        ..plan_from("[profile]\nname = \"damaged\"\n", TARGET)
    };
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let decision = report
        .conversion
        .decided
        .iter()
        .find(|decided| decided.requirement == ROW)
        .unwrap_or_else(|| panic!("{ROW} did not fail in the source"))
        .decision
        .clone();
    let said = report.conversion.rejected_destination.clone();
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (decision, said, output)
}

/// The middle of what is painted, as this reader draws it.
fn painted(bytes: &[u8]) -> [u8; 3] {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let list = pdf_model::interpret(&document, &page).display_list;
    let target = pdf_render::TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a small page");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("a filled rectangle");
    // Thirty units in from the left and up from the bottom, inside the rectangle.
    let row = raster.height as usize - 30;
    let at = (row * raster.width as usize + 30) * 4;
    [raster.data[at], raster.data[at + 1], raster.data[at + 2]]
}

/// Asserts that `source` converts under `replaced` with its colour where it was, to one level.
fn converts_unmoved(source: &[u8], replaced: bool) -> Decision {
    let (decision, output) = converted(source, replaced);
    let output = output.unwrap_or_else(|| panic!("no output: {decision:?}"));
    let held = holds(&output, TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    for (was, is) in painted(source).into_iter().zip(painted(&output)) {
        assert!(was.abs_diff(is) <= 1, "{was} became {is}");
    }
    decision
}

/// A grey one takes the shipped sRGB profile, which draws `DeviceGray` as this reader drew it.
#[test]
fn a_scanners_grey_profile_without_its_curve_is_replaced_and_no_grey_moves() {
    let decision = converts_unmoved(&under(*b"GRAY", 1, "0.4 g"), false);
    assert!(
        matches!(
            decision,
            Decision::Stated {
                rewrite: Rewrite::DestinationProfileReplaced,
                ..
            }
        ),
        "{decision:?}"
    );
}

/// A CMYK one takes the assumed inks', which drew the page's `DeviceCMYK`. A `DeviceGray` would
/// then be drawn as their black ink alone, so a page of it asks for the loss first.
#[test]
fn a_scanners_cmyk_profile_without_its_table_is_replaced_by_the_inks_that_were_assumed() {
    let decision = converts_unmoved(&under(*b"CMYK", 4, "0.4 0.2 0 0 k"), false);
    assert!(matches!(decision, Decision::Stated { .. }), "{decision:?}");

    let grey = under(*b"CMYK", 4, "0.4 g");
    let (decision, output) = converted(&grey, false);
    assert!(
        matches!(decision, Decision::Unauthorised { .. }),
        "{decision:?}"
    );
    assert!(output.is_none());
    let (_, output) = converted(&grey, true);
    let held = holds(&output.expect("the loss is authorised"), TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

/// The shipped grey profile with a curve of gamma 1.0: a grey value is its luminance.
fn linear_grey() -> Vec<u8> {
    let mut out = include_bytes!("../../../data/icc/quorra-srgb-grey.icc").to_vec();
    let count = u32::from_be_bytes(out[128..132].try_into().expect("a tag count"));
    let entry = (0..count as usize)
        .map(|tag| 132 + tag * 12)
        .find(|entry| out[*entry..*entry + 4] == *b"kTRC")
        .expect("a grey tone curve");
    let at = u32::from_be_bytes(out[entry + 4..entry + 8].try_into().expect("an offset")) as usize;
    // ICC.1:2022 clause 10.6: a `curveType` of no entries is the identity.
    out[at + 8..at + 12].copy_from_slice(&0u32.to_be_bytes());
    out[entry + 8..entry + 12].copy_from_slice(&12u32.to_be_bytes());
    out
}

/// A grey profile the operator supplies states its own greys, so the page's move and the loss is
/// asked for.
#[test]
fn a_supplied_profile_that_moves_the_greys_is_named_as_a_loss() {
    let source = under(*b"GRAY", 1, "0.4 g");
    let (decision, _, output) = converted_with(&source, false, Some(linear_grey()));
    assert!(
        matches!(decision, Decision::Unauthorised { .. }),
        "{decision:?}"
    );
    assert!(output.is_none());

    let (_, said, output) = converted_with(&source, true, Some(linear_grey()));
    let output = output.expect("the loss is authorised");
    let held = holds(&output, TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(painted(&source)[0].abs_diff(painted(&output)[0]) > 20);
    let said = said.expect("the report names the profile");
    assert!(said.contains("could not be read"), "{said}");
    assert!(said.contains("destination-profile-replaced"), "{said}");
}

/// The same of an RGB one, which decides `DeviceRGB` and no `DeviceGray`: a file of greys alone
/// loses nothing under it.
#[test]
fn a_supplied_rgb_profile_costs_the_loss_only_where_the_file_paints_in_rgb() {
    let supplied = || Some(include_bytes!("../../../data/icc/sRGB2014.icc").to_vec());
    let colours = under(*b"RGB ", 3, "0.4 0.2 0 rg");
    let (decision, _, _) = converted_with(&colours, false, supplied());
    assert!(
        matches!(decision, Decision::Unauthorised { .. }),
        "{decision:?}"
    );
    let greys = under(*b"RGB ", 3, "0.4 g");
    let (decision, said, output) = converted_with(&greys, false, supplied());
    let Decision::Stated { reinterprets, .. } = decision else {
        panic!("{decision:?}");
    };
    // Finding 3408-C06: the profile written is the operator's, and the sentence says so.
    assert!(
        reinterprets.contains("the operator supplied"),
        "{reinterprets}"
    );
    assert!(
        !reinterprets.contains("a file stating no intent would be given"),
        "{reinterprets}"
    );
    let output = output.expect("nothing is lost");
    assert_eq!(painted(&greys), painted(&output));
    assert!(said.expect("named").contains("drawn as before"));
}

/// A stream that holds no profile names no family, and ISO 32000-2 §8.6.5.5's Table 65 has its `/N`
/// say how many components it is for.
#[test]
fn a_profile_with_no_header_is_replaced_for_the_components_its_stream_states() {
    for (n, paint) in [(1, "0.4 g"), (3, "0.4 0.2 0 rg"), (4, "0.4 0.2 0 0 k")] {
        let source = under_bytes(&format!("/N {n}"), b"no profile", paint);
        let decision = converts_unmoved(&source, false);
        let Decision::Stated { reinterprets, .. } = decision else {
            panic!("{n}: {decision:?}");
        };
        assert!(
            reinterprets.contains("cannot draw through it"),
            "{reinterprets}"
        );
    }
}

/// Where the header and `/N` contradict each other, the profile is written for the colour the file
/// paints in, and no colour moves. The report says that the page decided it.
#[test]
fn a_header_its_stream_contradicts_leaves_the_family_to_the_page() {
    let decided = "what the pages paint decided that the profile written is for";
    for (space, n, paint, family) in [
        (*b"CMYK", 3, "0.4 0.2 0 rg", "DeviceRGB"),
        (*b"RGB ", 4, "0.4 0.2 0 0 k", "DeviceCMYK"),
        (*b"CMYK", 3, "0.4 g", "DeviceGray"),
    ] {
        let source = under(space, n, paint);
        let decision = converts_unmoved(&source, false);
        assert!(matches!(decision, Decision::Stated { .. }), "{decision:?}");
        let said = converted_with(&source, false, None).1.expect("named");
        assert!(said.contains(&format!("{decided} {family}")), "{said}");
    }
    let agreeing = under(*b"RGB ", 3, "0.4 0.2 0 rg");
    let said = converted_with(&agreeing, false, None).1.expect("named");
    assert!(!said.contains(decided), "{said}");
}

/// One output intent licenses `DeviceRGB` or `DeviceCMYK` and not both, so a file painting in both
/// under a profile that names neither is refused, with that reason.
#[test]
fn a_profile_of_no_family_over_a_page_of_two_is_refused_with_the_reason() {
    let paint = "0.4 0.2 0 0 k 0 0 5 5 re f 0.4 0.2 0 rg";
    let (decision, output) = converted(&under_bytes("/N 4", b"no profile", paint), true);
    let Decision::Refused(because) = &decision else {
        panic!("{decision:?}");
    };
    let because = format!("{because:?}");
    assert!(because.contains("DeviceRGB and in DeviceCMYK"), "{because}");
    assert!(output.is_none());
}

/// A stream that stops inside its data gives the page no profile (ISO 32000-2 §7.4.1, ADR 10477),
/// whatever the bytes before the stop hold: no colour was drawn through it, so it does not become
/// a default colour space.
#[test]
fn a_profile_whose_stream_stops_short_is_not_what_drew_the_page() {
    let mut profile = include_bytes!("../../../data/icc/sRGB2014.icc").to_vec();
    profile[12..16].copy_from_slice(b"scnr");
    // RFC 1951 section 3.2.4's stored block, stating two bytes more than follow.
    let length = u16::try_from(profile.len() + 2).expect("a small profile");
    let mut data = vec![0x78, 0x01, 0x01];
    data.extend(length.to_le_bytes());
    data.extend((!length).to_le_bytes());
    data.extend(&profile);
    let source = under_bytes("/N 3 /Filter /FlateDecode", &data, "0.4 0.2 0 rg");
    // The rows on the stream's own data are not answered here, so nothing is written.
    let (decision, _) = converted(&source, false);
    let Decision::Stated { reinterprets, .. } = decision else {
        panic!("{decision:?}");
    };
    assert!(
        reinterprets.contains("cannot draw through it"),
        "{reinterprets}"
    );
}
