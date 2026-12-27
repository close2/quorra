//! `archive_damaged_destination`: a destination profile of a class ISO 19005-2 section 6.2.3 does not
//! admit, over grey or CMYK, that this reader cannot read (review 3384's C08, ADR 10479).
//!
//! The page was then drawn as though the file stated no output intent, so what the converter writes
//! in the profile's place is what a file without one is given: the shipped sRGB profile for grey,
//! and for CMYK that of the inks this renderer assumes.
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
    Conforming {
        catalog: "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
                  /OutputConditionIdentifier (Producer's own) /DestOutputProfile 6 0 R >>]"
            .to_owned(),
        binary_objects: vec![stream(&format!("/N {n}"), &without_a_transform(space))],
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
    let plan = ArchivePlan {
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
    (decision, sinks.into_outputs().pop().map(|(_, bytes)| bytes))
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
