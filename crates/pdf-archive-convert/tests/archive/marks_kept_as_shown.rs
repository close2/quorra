//! What the window draws of an annotation ISO 19005 does not admit stays on its page (ADR 9871).
//!
//! The owner's rule for the converter is that the output shows what the screen shows, so each
//! expected value is the source's own page as this viewer draws it, compared with the output's page
//! pixel for pixel: ISO 32000-2 §12.5.5 fixes where an appearance goes, and the marks moved into the
//! page's content go there and in the order the page listed them.

use super::annotation_flags::{raster, shipped};
use super::*;

/// The two profiles the finding names, and the one that states its losses.
const PROFILES: [&str; 3] = ["at-least-a-scan", "as-shown", "state-every-loss"];

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A form of forty units filled in `colour`.
fn filled(colour: &str) -> Vec<u8> {
    let marks = format!("{colour} rg 0 0 40 40 re f\n");
    stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
            marks.len()
        ),
        marks.as_bytes(),
    )
}

/// One page whose `/Annots` is `annots`, over `objects` and `forms`.
fn a_page(target: Target, annots: &str, objects: &[&str], forms: Vec<Vec<u8>>) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        page: format!("/Annots [{annots}]"),
        objects: objects.iter().map(|object| (*object).to_owned()).collect(),
        binary_objects: forms,
        ..base
    }
    .build()
}

/// Converts `source` under each profile at `target` and holds that its page draws what it drew.
fn assert_the_page_is_as_shown(source: &[u8], target: Target) {
    let before = raster(source);
    for profile in PROFILES {
        let (report, output) = convert_with_plan(source, &shipped(profile, target));
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{profile} {target}: {text}"));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{profile} {target}"
        );
        let after = raster(&output);
        assert_eq!(
            (before.width, before.height),
            (after.width, after.height),
            "{profile} {target}"
        );
        assert!(
            before.data == after.data,
            "{profile} {target}: the page draws something else: {text}"
        );
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        assert_eq!(
            pdf_model::Pages::new(&held).len(),
            1,
            "{profile} {target}: no page is appended: {text}"
        );
    }
}

#[test]
fn a_movie_written_directly_in_the_annots_array_leaves_its_red_square_where_it_was() {
    for target in TARGETS {
        let source = a_page(
            target,
            "<< /Type /Annot /Subtype /Movie /Rect [20 30 60 70] /F 4 /AP << /N 6 0 R >> >>",
            &[],
            vec![filled("1 0 0")],
        );
        assert_the_page_is_as_shown(&source, target);
    }
}

#[test]
fn an_icon_this_viewer_draws_for_a_file_stating_none_stays_and_is_named_as_its_drawing() {
    // §12.5.6.16's Sound with no `/AP`: the window draws an icon, so the page keeps it, and the
    // report says whose drawing it is rather than call it the producer's (`doc/questions/A48`).
    for target in TARGETS {
        let source = a_page(
            target,
            "6 0 R",
            &["<< /Type /Annot /Subtype /Sound /Rect [100 30 140 70] /F 4 >>"],
            Vec::new(),
        );
        assert_the_page_is_as_shown(&source, target);
        let (report, _) = convert_with_plan(&source, &shipped("as-shown", target));
        let kept = &conversion(&report).preserved;
        assert_eq!(kept.len(), 1, "{target}: {kept:?}");
        assert!(
            kept[0].subject.contains("as this viewer draws it"),
            "{target}: {}",
            kept[0].subject
        );
    }
}

#[test]
fn marks_a_later_annotation_covers_go_into_the_page_under_it() {
    // This viewer paints a page's annotations in the order `/Annots` lists them, over its content.
    // The Square listed after the Sound was over it on the screen and is over it in the output.
    for target in TARGETS {
        let source = a_page(
            target,
            "6 0 R 7 0 R",
            &[
                "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 8 0 R >> >>",
                "<< /Type /Annot /Subtype /Square /Rect [40 40 80 80] /F 4 /AP << /N 9 0 R >> >>",
            ],
            vec![filled("1 0 0"), filled("0 0 1")],
        );
        assert_the_page_is_as_shown(&source, target);
    }
}

#[test]
fn two_removed_annotations_of_two_requirements_keep_their_order() {
    // At PDF/A-4 the 3D row and the Sound row report their annotations apart. The page lists the 3D
    // first, so the Sound covers it, and the content draws them in that order.
    let target = Target::Four(Flavour::Plain);
    let source = a_page(
        target,
        "6 0 R 7 0 R",
        &[
            "<< /Type /Annot /Subtype /3D /Rect [20 30 60 70] /F 4 /AP << /N 8 0 R >> >>",
            "<< /Type /Annot /Subtype /Sound /Rect [40 40 80 80] /F 4 /AP << /N 9 0 R >> >>",
        ],
        vec![filled("1 0 0"), filled("0 0 1")],
    );
    assert_the_page_is_as_shown(&source, target);
}

/// A page whose Sound has the appearance `marks`, over the content `contents`. Object 8 is a structure
/// tree's root, for a `catalog` that names it.
fn a_sound_drawn_by(target: Target, marks: &str, catalog: &str, contents: &str) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        catalog: catalog.to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    marks.len()
                ),
                marks.as_bytes(),
            ),
            b"<< /Type /StructTreeRoot >>".to_vec(),
        ],
        contents: Some((String::new(), contents.as_bytes().to_vec())),
        ..base
    }
    .build()
}

/// The colour in the middle of the Sound's rectangle and in the middle of the content's square, on
/// the page as this viewer draws it whatever operators it passes over.
fn middles(pdf: &[u8]) -> [Vec<u8>; 2] {
    middles_of(pdf, 0)
}

/// [`middles`] of the page `index`, counted from zero.
fn middles_of(pdf: &[u8], index: usize) -> [Vec<u8>; 2] {
    use pdf_render::Rasterizer as _;
    let document = Document::open_with_limits(pdf.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(index).expect("a page");
    let list = pdf_model::interpret(&document, &page).display_list;
    let size = pdf_render::TargetSpec::for_page(&list, 1.0, 16 << 20).expect("a small page");
    let drawn = render_cpu::CpuRasterizer::new()
        .rasterize(&list, size)
        .expect("it is drawn");
    let width = usize::try_from(drawn.width).expect("a small raster");
    let rows: Vec<&[u8]> = drawn
        .data
        .chunks_exact(width.saturating_mul(4))
        .rev()
        .collect();
    [(40, 50), (74, 74)]
        .map(|(x, y): (usize, usize)| rows[y].as_chunks::<4>().0.get(x).expect("a pixel").to_vec())
}

/// Converts `source` under each profile and holds that the Sound's marks are in a picture of their
/// page, which draws in both places what the source drew there.
fn assert_the_marks_are_in_the_picture(source: &[u8], target: Target, profiles: &[&str]) {
    let before = middles(source);
    assert_ne!(before[0], before[1], "the source draws both");
    for &profile in profiles {
        let (report, output) = convert_with_plan(source, &shipped(profile, target));
        let conversion = conversion(&report);
        let text = conversion.render();
        let output = output.unwrap_or_else(|| panic!("{profile} {target}: {text}"));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{profile} {target}"
        );
        assert_eq!(middles(&output), before, "{profile} {target}: {text}");
        let placed: Vec<&str> = conversion
            .preserved
            .iter()
            .map(|row| row.placement)
            .collect();
        assert!(
            placed.contains(&pdf_archive_convert::PLACEMENT_IN_A_PICTURE),
            "{profile} {target}: {text}"
        );
        assert!(
            conversion
                .removed_annotations
                .iter()
                .all(|removed| removed.marks_not_kept.is_none()),
            "{profile} {target}: no mark went: {text}"
        );
    }
}

const RED: &str = "1 0 0 rg 0 0 40 40 re f\n";

const BLUE_SQUARE: &str = "0 0 1 rg 70 70 9 9 re f";

#[test]
fn marks_beside_an_operator_no_standard_defines_are_drawn_into_the_picture_of_their_page() {
    // ISO 32000-2 §7.8.2 has the reader skip the operator, so the window draws the square; ISO
    // 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2 forbid it in every content stream, so the
    // form can go into no page of the output as it is.
    for target in TARGETS {
        let source = a_sound_drawn_by(target, &format!("{RED}1 2 zz\n"), "", BLUE_SQUARE);
        assert_the_marks_are_in_the_picture(&source, target, &PROFILES);
    }
}

#[test]
fn marks_no_page_can_be_appended_for_are_drawn_into_the_picture_of_their_page() {
    // A tagged document's marks go onto an appended page, outside its structure tree (`A1011`). ISO
    // 32000-2 §12.4.2 has a page label tree state a label for every page, so a tree whose /Nums is no
    // array cannot be given the one an appended page needs, and none is written. That is so of the page
    // `state-every-loss` states its losses on too, so that profile is not asked.
    for target in TARGETS {
        let source = a_sound_drawn_by(
            target,
            RED,
            "/PageLabels << /Nums 7 >> /MarkInfo << /Marked true >> /StructTreeRoot << /Type \
             /StructTreeRoot >>",
            BLUE_SQUARE,
        );
        assert_the_marks_are_in_the_picture(&source, target, &PROFILES[..2]);
    }
}

/// ISO 32000-2 §12.5.2 gives an annotation one page. A file may list one on two all the same, and
/// the window draws it on both. Where no page can be appended for its marks, each of the two is
/// kept as the picture that holds them.
#[test]
fn marks_two_pages_list_are_drawn_into_the_picture_of_each() {
    for target in TARGETS {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let content = |colour: &str| {
            let marks = format!("{colour} rg 70 70 9 9 re f");
            stream(&format!("/Length {}", marks.len()), marks.as_bytes())
        };
        let source = Conforming {
            catalog: "/PageLabels << /Nums 7 >> /MarkInfo << /Marked true >> /StructTreeRoot << \
                      /Type /StructTreeRoot >>"
                .to_owned(),
            page: "/Annots [7 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents \
                 9 0 R /Annots [7 0 R] >>"
                    .to_owned(),
                "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 8 0 R >> >>"
                    .to_owned(),
            ],
            more_pages: vec![6],
            binary_objects: vec![filled("1 0 0"), content("0 0 1")],
            contents: Some((String::new(), BLUE_SQUARE.as_bytes().to_vec())),
            ..base
        }
        .build();
        for profile in &PROFILES[..2] {
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let conversion = conversion(&report);
            let text = conversion.render();
            let output = output.unwrap_or_else(|| panic!("{profile} {target}: {text}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            for page in 0..2 {
                assert_eq!(
                    middles_of(&output, page),
                    middles_of(&source, page),
                    "{profile} {target} page {page}: {text}"
                );
            }
            assert!(
                conversion
                    .removed_annotations
                    .iter()
                    .all(|removed| removed.marks_not_kept.is_none()),
                "{profile} {target}: {text}"
            );
        }
    }
}

/// Two pages of a document no page can be appended to. The first shows a Square that stays (object
/// 8), a Sound listed after it over the same rectangle (object 9) and, where `beside`, a second
/// Sound clear of both (object 10); the second page (object 6) shows a Sound alone (object 7). The
/// second page's `/Contents` is an array one part of which is no reference, so no marks go into it at
/// either part of the standard, and where `tagged` none go into the first's either.
fn marks_no_picture_holds_beside_marks_one_does(
    target: Target,
    tagged: bool,
    beside: bool,
) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    let marked = |subtype: &str, rect: &str| {
        format!("<< /Type /Annot /Subtype /{subtype} /Rect [{rect}] /F 4 /AP << /N 11 0 R >> >>")
    };
    let second = if beside { " 10 0 R" } else { "" };
    // An array one of whose parts is stated in its place, which neither part of the standard asks to
    // be mended and which no stream can be put before and after.
    let nested = BLUE_SQUARE;
    Conforming {
        catalog: if tagged {
            "/PageLabels << /Nums 7 >> /MarkInfo << /Marked true >> /StructTreeRoot << /Type \
             /StructTreeRoot >>"
        } else {
            "/PageLabels << /Nums 7 >>"
        }
        .to_owned(),
        page: format!("/Annots [8 0 R 9 0 R{second}]"),
        objects: vec![
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents [12 0 R null] \
             /Annots [7 0 R] >>"
                .to_owned(),
            marked("Sound", "20 30 60 70"),
            marked("Square", "20 30 60 70"),
            marked("Sound", "20 30 60 70"),
            marked("Sound", "120 30 160 70"),
        ],
        more_pages: vec![6],
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    RED.len()
                ),
                RED.as_bytes(),
            ),
            stream(&format!("/Length {}", nested.len()), nested.as_bytes()),
        ],
        contents: Some((String::new(), BLUE_SQUARE.as_bytes().to_vec())),
        ..base
    }
    .build()
}

#[test]
fn a_page_whose_marks_no_picture_holds_is_not_kept_as_one() {
    // The picture is a page's content, which ISO 32000-2 §12.5.5 puts under every annotation, so the
    // first page's Sound would come to lie under the Square it was painted over. A picture of that
    // page would lose its text and not keep the Sound; the second page's keeps what it is taken for.
    // A second Sound on the first page asks for a picture where its own page cannot take it, which a
    // tagged document's does not, and for none where it can.
    for target in TARGETS {
        for (tagged, beside, expected) in [
            (false, false, &[2][..]),
            (false, true, &[2]),
            (true, false, &[2]),
            (true, true, &[1, 2]),
        ] {
            let source = marks_no_picture_holds_beside_marks_one_does(target, tagged, beside);
            for profile in &PROFILES[..2] {
                let (report, _) = convert_with_plan(&source, &shipped(profile, target));
                let conversion = conversion(&report);
                let text = conversion.render();
                let pictured: Vec<usize> = conversion
                    .photographed
                    .iter()
                    .map(|page| page.page)
                    .collect();
                assert_eq!(
                    pictured, expected,
                    "{profile} {target} {tagged} {beside}: {text}"
                );
                let why = |number: u32| {
                    conversion
                        .removed_annotations
                        .iter()
                        .find(|removed| removed.at.number == number)
                        .unwrap_or_else(|| panic!("{number} is removed: {text}"))
                        .marks_not_kept
                        .clone()
                };
                assert_eq!(why(7), None, "{profile} {target}: {text}");
                if beside {
                    assert_eq!(why(10), None, "{profile} {target}: {text}");
                }
                let covered = why(9).unwrap_or_else(|| panic!("{profile} {target}: {text}"));
                assert!(
                    covered
                        .contains("nor does a picture of the page take them, because a remaining"),
                    "{profile} {target}: {covered}"
                );
            }
        }
    }
}

/// ISO 19005-2 section 6.1.13 holds a file to 28 nested graphics states and ISO 19005-4 states no
/// such limit, so the bracket round a page's content that already nests 28 is refused for part 2
/// alone: at part 4 the marks go into the page and it stays text (ADR 9982).
#[test]
fn a_limit_part_two_states_sends_no_marks_away_at_part_four() {
    for (target, in_the_page) in [(TARGETS[0], false), (TARGETS[1], true)] {
        let content = format!("{}{BLUE_SQUARE}{}", "q ".repeat(28), " Q".repeat(28));
        let source = a_sound_drawn_by(target, RED, "", &content);
        for profile in &PROFILES[..2] {
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{text}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(conversion(&report).photographed, [], "{text}");
            let placed: Vec<&str> = conversion(&report)
                .preserved
                .iter()
                .map(|kept| kept.placement)
                .collect();
            assert_eq!(placed.len(), 1, "{text}");
            let document = Document::open(output).expect("it opens");
            let pages = pdf_model::Pages::new(&document).every().len();
            assert_eq!(pages == 1, in_the_page, "{profile} {target}: {text}");
        }
    }
}

#[test]
fn a_fault_in_the_marks_of_a_tagged_or_layered_document_is_drawn_into_the_picture() {
    // The four annotation rows admit what a picture takes beside its page, the leaves of the
    // structure tree and the choice of a layer, and it is their picture (ADR 9871).
    for catalog in [
        "/MarkInfo << /Marked true >> /StructTreeRoot 8 0 R",
        "/OCProperties << /OCGs [] /D << /Name (All) /Order [] >> >>",
    ] {
        for target in TARGETS {
            let source = a_sound_drawn_by(target, &format!("{RED}1 2 zz\n"), catalog, BLUE_SQUARE);
            assert_the_marks_are_in_the_picture(&source, target, &PROFILES[..2]);
        }
    }
}
