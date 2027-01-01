//! A content stream's integer past ISO 19005-2 section 6.1.13's bound is written as the real of the
//! same value, a period after its last digit, and nothing else moves (`doc/adr/3533`).
//!
//! The expected values come from ISO 32000-2 §7.3.3, which makes an integer and a real two
//! spellings of a mathematical number, spells the real with "a leading, trailing, or embedded
//! PERIOD", and says "\[w]herever a real number is expected, an integer may be used instead" — and
//! from ISO 19005-2 section 6.1.13, which bounds integers at ±2^31 and reals at ±3.403×10^38. The
//! period is written only where the operator's operands are numbers; where §7.3.3 expects an
//! integer, a real "shall not be present", and the row keeps the target's refusal.
use super::*;

const ROW: &str = "implementation-limits/values-written-in-content-streams";

/// A page whose content stream is `data`, written whole.
fn a_page_drawing(data: &[u8]) -> Vec<u8> {
    Conforming {
        contents: Some((String::new(), data.to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// `data` with every `.` removed, which is what the source said where the conversion added one.
fn without_periods_after_wide_runs(data: &[u8]) -> Vec<u8> {
    let text = String::from_utf8(data.to_vec()).expect("ASCII");
    text.replace(
        "2366454844678207931159090160467968.",
        "2366454844678207931159090160467968",
    )
    .into_bytes()
}

#[test]
fn a_wide_path_operand_is_written_as_the_real_of_its_value_and_nothing_else_moves() {
    let drawn: &[u8] =
        b"q 0 0 m 2366454844678207931159090160467968 -2366454844678207931159090160467968 l S Q";
    let source = a_page_drawing(drawn);
    let plan = plan_from(
        pdf_archive_convert::profiles::named("as-shown")
            .expect("a shipped profile")
            .text,
        Target::Two(Level::B),
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, ROW),
        Decision::Mechanical(Rewrite::IntegerWrittenAsReal)
    );
    let output = output.expect("a file is written");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    let contents = decoded_contents(&output);
    assert_eq!(
        contents.len(),
        drawn.len() + 2,
        "{}",
        String::from_utf8_lossy(&contents)
    );
    assert!(
        String::from_utf8_lossy(&contents)
            .contains("2366454844678207931159090160467968. -2366454844678207931159090160467968. l"),
        "{}",
        String::from_utf8_lossy(&contents)
    );
    // Every byte that is not one of the two periods is the producer's.
    assert_eq!(without_periods_after_wide_runs(&contents), drawn);
}

#[test]
fn an_operand_where_an_integer_is_expected_keeps_the_targets_refusal() {
    let source = a_page_drawing(b"BT 3000000000 Tr ET");
    let plan = plan_from(
        pdf_archive_convert::profiles::named("as-shown")
            .expect("a shipped profile")
            .text,
        Target::Two(Level::B),
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        matches!(
            decision(&report, ROW),
            Decision::Refused(Because::NotThisTarget(_))
        ),
        "{:?}",
        decision(&report, ROW)
    );
    assert!(output.is_none());
}

#[test]
fn a_page_holding_only_integers_a_period_answers_is_not_photographed_where_the_profile_may() {
    // `at-least-a-scan` grants `page-as-image`, and a page is photographed for this row only where
    // a value no period answers is on it (A1176, ADR 7293): this one keeps its text.
    let drawn: &[u8] = b"q 0 0 m 2366454844678207931159090160467968 0 l S Q";
    let plan = plan_from(
        pdf_archive_convert::profiles::named("at-least-a-scan")
            .expect("a shipped profile")
            .text,
        Target::Two(Level::B),
    );
    let (report, output) = convert_with_plan(&a_page_drawing(drawn), &plan);
    assert_eq!(
        decision(&report, ROW),
        Decision::Mechanical(Rewrite::IntegerWrittenAsReal)
    );
    assert_eq!(
        conversion(&report).photographed.len(),
        0,
        "no page is photographed"
    );
    assert!(output.is_some());
}

const BASE_STANDARD: &str = "conformance/adheres-to-the-base-standard";

/// ISO 19005-4 bounds no value, and an integer no 64-bit integer holds still needs a repair to be
/// read, which section 5.1 does not admit. The same period answers it there, and an integer the
/// part 2 row would count and 64 bits hold is left as it is (ADR 11612).
#[test]
fn part_four_writes_the_integers_it_needed_a_repair_to_read_and_no_other() {
    let target = Target::Four(Flavour::Plain);
    let source = Conforming {
        contents: Some((
            String::new(),
            b"q 0 0 m 2366454844678207931159090160467968 0 l 3000000000 5 l S Q".to_vec(),
        )),
        ..Conforming::default()
    }
    .build();
    for profile in ["as-shown", "at-least-a-scan"] {
        let plan = annotation_flags::shipped(profile, target);
        let (report, output) = convert_with_plan(&source, &plan);
        let output = written(&report, output);
        assert_eq!(
            decision(&report, BASE_STANDARD),
            Decision::Mechanical(Rewrite::IntegerWrittenAsReal),
            "{profile}"
        );
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            String::from_utf8_lossy(&decoded_contents(&output)),
            "q 0 0 m 2366454844678207931159090160467968. 0 l 3000000000 5 l S Q",
            "{profile}"
        );
        assert!(conversion(&report).photographed.is_empty(), "{profile}");
        for_verapdf(&format!("wide-integer-{profile}.pdf"), &output);
    }
}

/// Where §7.3.3 lets no real stand — the operand of `Tr` — the page that states the integer is the
/// picture, and not the document.
#[test]
fn part_four_pictures_the_page_whose_integer_no_period_answers() {
    let target = Target::Four(Flavour::Plain);
    let source = Conforming {
        contents: Some((
            String::new(),
            b"0 0 1 rg 20 20 60 60 re f BT 30000000000000000000 Tr ET".to_vec(),
        )),
        more_pages: vec![6],
        objects: vec![
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>".to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let plan = annotation_flags::shipped("at-least-a-scan", target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = written(&report, output);
    let text = conversion(&report).render();
    assert!(conversion(&report).document_as_pictures.is_none(), "{text}");
    let pages: Vec<usize> = conversion(&report)
        .photographed
        .iter()
        .map(|page| page.page)
        .collect();
    assert_eq!(pages, [1], "{text}");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{text}"
    );
}
