//! `evidence` at the transfer-function rows: each page a removed function reaches is drawn with the
//! function and without it, and the report and the file's own history say what was found
//! (`doc/pdf-a-conversion-limits.md` section 4.8, `doc/questions/A2654`, `doc/adr/9817`).
//!
//! ISO 32000-2 §10.5: a transfer function maps a colour component to the one the device is given,
//! so the inverting function here paints §8.6.4.3's blue as yellow until it goes.

use super::*;
use pdf_archive_convert::profiles::SHIPPED;
use pdf_archive_convert::{Configuration, PageDrawnTwice, WithoutTheFunction};

const TR: &str = "graphics/no-transfer-function-in-a-graphics-state";
const TR2: &str = "graphics/second-transfer-function-is-default";

/// Three pages reaching the inverting function through `key`: one painting fifty units square
/// under it, one that sets the identity again before it paints, and one of 14400 units a side,
/// whose 207 million pixels are past what the comparison draws.
fn three_pages(key: &str) -> Vec<u8> {
    three_pages_with(key, Packet::Identification)
}

/// [`three_pages`] with a packet of its own.
pub(super) fn three_pages_with(key: &str, metadata: Packet) -> Vec<u8> {
    let content =
        |marks: &str| format!("<< /Length {} >>\nstream\n{marks}\nendstream", marks.len());
    let page = |side: u32, contents: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {side} {side}] /Resources \
             << /ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
             /ExtGState << /G0 6 0 R /G1 7 0 R >> >> /Contents {contents} 0 R >>"
        )
    };
    Conforming {
        resources: "/ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
             /ExtGState << /G0 6 0 R /G1 7 0 R >>"
            .to_owned(),
        objects: vec![
            format!("<< /Type /ExtGState /{key} /Identity >>"),
            format!("<< /Type /ExtGState /{key} 8 0 R >>"),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
            page(200, 10),
            content("/G1 gs /G0 gs /Cal cs 0 0 1 sc 10 10 50 50 re f"),
            page(14_400, 12),
            content("/G1 gs /Cal cs 0 0 1 sc 10 10 50 50 re f"),
        ],
        more_pages: vec![9, 11],
        contents: Some((
            String::new(),
            b"/G1 gs /Cal cs 0 0 1 sc 10 10 50 50 re f".to_vec(),
        )),
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        metadata,
        ..Conforming::default()
    }
    .build()
}

/// The row answered `preserve` with `keep = "attach"` and `evidence` as given.
fn kept_with_evidence(row: &str, evidence: &str) -> String {
    format!(
        "[site.\"{row}\"]\nremedy = \"preserve\"\nkeep = \"attach\"\nevidence = \"{evidence}\"\n"
    )
}

/// What the three pages show: the square's fifty by fifty pixels of the page's two hundred by two
/// hundred at one pixel a unit, nothing, and a page nobody drew.
fn assert_each_page_is_told(pages: &[PageDrawnTwice]) {
    assert_eq!(
        pages.iter().map(|page| page.page).collect::<Vec<_>>(),
        [1, 2, 3],
        "{pages:?}"
    );
    assert_eq!(
        pages[0].found,
        WithoutTheFunction::Changed {
            pixels: 2500,
            of: 40_000
        }
    );
    assert_eq!(pages[1].found, WithoutTheFunction::Unchanged);
    assert!(
        matches!(pages[2].found, WithoutTheFunction::NotDrawn(_)),
        "a page not drawn is never counted unchanged: {:?}",
        pages[2]
    );
}

#[test]
fn each_page_a_function_reaches_is_drawn_both_ways_and_told() {
    let target = Target::Four(Flavour::F);
    for (key, row) in [("TR", TR), ("TR2", TR2)] {
        let text = kept_with_evidence(row, "always");
        let config = Configuration::read(&text, target).expect("it loads");
        assert!(
            config.unbuilt(target).is_empty(),
            "{:?}",
            config.unbuilt(target)
        );
        let (report, output) = convert_with_plan(&three_pages(key), &plan_from(&text, target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_each_page_is_told(&conversion(&report).pages_drawn_twice);
        let text = String::from_utf8_lossy(&output);
        for said in [
            "page 1 changes in 2500 of 40000 pixels",
            "page 2 is the same in every pixel",
            "page 3 was not compared",
        ] {
            assert!(text.contains(said), "the history says {said:?}");
        }
    }
}

/// `when-it-changes` leaves the page that stayed the same out of the list, and neither the changed
/// page nor the one that was not drawn.
#[test]
fn a_page_that_stays_the_same_is_counted_where_only_changes_are_asked_for() {
    let target = Target::Four(Flavour::F);
    let plan = plan_from(&kept_with_evidence(TR, "when-it-changes"), target);
    let (report, output) = convert_with_plan(&three_pages("TR"), &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let named: Vec<usize> = conversion(&report)
        .pages_drawn_twice
        .iter()
        .map(|page| page.page)
        .collect();
    assert_eq!(named, [1, 3]);
    assert!(
        String::from_utf8_lossy(&output).contains("1 page(s) are the same in every pixel"),
        "the history counts it"
    );
}

/// A row that asks for no evidence draws nothing.
#[test]
fn no_page_is_drawn_twice_where_no_row_asks() {
    let target = Target::Four(Flavour::F);
    let text = format!("[site.\"{TR}\"]\nremedy = \"preserve\"\nkeep = \"attach\"\n");
    let (report, output) = convert_with_plan(&three_pages("TR"), &plan_from(&text, target));
    assert!(output.is_some());
    assert_eq!(conversion(&report).pages_drawn_twice, []);
}

/// `evidence` beside a remedy that keeps no function is refused by name where the file is read:
/// nothing would be drawn, and nothing would say so.
#[test]
fn evidence_beside_a_discard_is_refused_by_name() {
    let text = format!("[site.\"{TR}\"]\nremedy = \"discard\"\nevidence = \"always\"\n");
    let error = Configuration::read(&text, Target::Four(Flavour::F)).expect_err("it is refused");
    let said = error.to_string();
    assert!(said.contains("evidence"), "{said}");
    assert!(said.contains("nothing is drawn"), "{said}");
}

/// The three shipped profiles that ask for the evidence convert at the two targets that hold the
/// file. Where none is held the two that lose nothing stop, and `state-every-loss` keeps the pages
/// as pictures.
#[test]
fn the_profiles_asking_for_the_evidence_convert_where_the_function_is_kept() {
    for shipped in SHIPPED {
        if !["keep-everything", "no-data-loss", "state-every-loss"].contains(&shipped.name) {
            continue;
        }
        for (target, converts) in [
            (Target::Four(Flavour::F), true),
            (Target::Four(Flavour::E), true),
            (
                Target::Four(Flavour::Plain),
                shipped.name == "state-every-loss",
            ),
        ] {
            let config = Configuration::read(shipped.text, target).expect("it reads");
            let plan = ArchivePlan {
                authorised: config.everywhere(),
                stopped: config.stopped(target),
                ..plan_from(shipped.text, target)
            };
            for (key, row) in [("TR", TR), ("TR2", TR2)] {
                if converts && key == "TR2" && target == Target::Four(Flavour::Plain) {
                    // The largest page a file may state is drawn whole, which once is enough of.
                    continue;
                }
                let (report, output) = convert_with_plan(&three_pages(key), &plan);
                assert_eq!(
                    output.is_some(),
                    converts,
                    "{} at {target}, {row}: {}",
                    shipped.name,
                    conversion(&report).render()
                );
                if target != Target::Four(Flavour::Plain) {
                    assert_each_page_is_told(&conversion(&report).pages_drawn_twice);
                }
            }
        }
    }
}
