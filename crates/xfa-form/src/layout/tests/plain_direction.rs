//! Plain text's direction (pages 56–60 and 282, ADR 8317): one UAX #9 resolution for plain and
//! rich text, each expected value from the page named, in the fixed-pitch host's measures (every
//! character 5 points wide at the 10-point default, so a one-inch draw is 72 wide).

use super::{laid, named, near};
use crate::layout::TextRun;

/// Each run's text, left edge and direction.
fn directed(runs: &[TextRun]) -> Vec<(&str, f64, bool)> {
    runs.iter()
        .map(|run| (run.text.as_str(), run.x, run.right_to_left))
        .collect()
}

fn directed_are(runs: &[TextRun], expected: &[(&str, f64, bool)]) {
    let directed = directed(runs);
    assert_eq!(directed.len(), expected.len(), "{directed:?}");
    for (run, want) in directed.iter().zip(expected) {
        assert!(
            run.0 == want.0 && near(run.1, want.1) && run.2 == want.2,
            "{directed:?} is not {expected:?}"
        );
    }
}

/// A draw of plain text in `locale`, one inch wide, holding `text`, its `para` stating `para`.
fn plain_in(
    locale: &str,
    para: &str,
    text: &str,
) -> (crate::template::Template, crate::layout::Layout) {
    laid(&format!(
        "<draw name=\"P\" w=\"1in\" h=\"1in\" locale=\"{locale}\"><para {para}/><value><text>{text}\
         </text></value></draw>"
    ))
}

/// Page 57's paragraph as plain text: the draw's locale is Hebrew, so its line starts at the right
/// margin (page 58) and is aligned there where `hAlign` is not stated (page 282); a Latin phrase
/// keeps its own order between the Hebrew words, the first of which lies rightmost — the same
/// runs rich text of the same characters is set as.
#[test]
fn page_57s_paragraph_as_plain_text_flows_from_the_right() {
    let (template, layout) = plain_in("he_IL", "", "\u{5D0}\u{5D1} \u{5D2}\u{5D3}");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "P").text,
        &[("\u{5D0}\u{5D1} \u{5D2}\u{5D3}", 72.0 - 25.0, true)],
    );
    let (template, layout) = plain_in("he_IL", "", "\u{5D0}\u{5D1} cd \u{5D2}\u{5D3}");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "P").text,
        &[
            (" \u{5D2}\u{5D3}", 32.0, true),
            ("cd", 47.0, false),
            ("\u{5D0}\u{5D1} ", 57.0, true),
        ],
    );
    // A stated `hAlign` is kept (page 59): `left` is the left edge in either direction.
    let (template, layout) = plain_in("he_IL", "hAlign=\"left\"", "\u{5D0}\u{5D1}");
    directed_are(
        &named(&template, &layout, "P").text,
        &[("\u{5D0}\u{5D1}", 0.0, true)],
    );
}

/// Page 282: in a right-to-left locale the unstated alignment is right, for Latin digits too,
/// which keep their order (UAX #9 rule W7 makes them left to right in a right-to-left paragraph).
#[test]
fn digits_in_a_right_to_left_locale_align_right_in_their_own_order() {
    let (template, layout) = plain_in("ar_SA", "", "123");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "P").text,
        &[("123", 72.0 - 15.0, false)],
    );
}

/// A left-to-right paragraph (`en_US`) holding a Hebrew phrase: the phrase is a segment of its own,
/// reversed in place, and the paragraph stays at the left (page 57).
#[test]
fn a_hebrew_phrase_in_left_to_right_plain_text_is_a_segment_of_its_own() {
    let (template, layout) = plain_in("en_US", "", "ab \u{5D0}\u{5D1} \u{5D2}\u{5D3} cd");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "P").text,
        &[
            ("ab ", 0.0, false),
            ("\u{5D0}\u{5D1} \u{5D2}\u{5D3}", 15.0, true),
            (" cd", 40.0, false),
        ],
    );
    // Latin text in a left-to-right locale is set as before, one run from the left.
    let (template, layout) = plain_in("en_US", "", "ab cd");
    directed_are(
        &named(&template, &layout, "P").text,
        &[("ab cd", 0.0, false)],
    );
}

/// Page 58: each record and each paragraph of right-to-left plain text starts at the right margin,
/// its first line's `textIndent` in from the right, and page 61's space between paragraphs is
/// kept.
#[test]
fn right_to_left_records_and_paragraphs_start_at_the_right_margin() {
    let (template, layout) = plain_in(
        "he_IL",
        "textIndent=\"10pt\" spaceAbove=\"4pt\"",
        "\u{5D0}\u{5D1}\n\u{5D2}\u{2029}\u{5D3}",
    );
    assert_eq!(layout.declined, []);
    let runs = &named(&template, &layout, "P").text;
    directed_are(
        runs,
        &[
            ("\u{5D0}\u{5D1}", 72.0 - 10.0 - 10.0, true),
            ("\u{5D2}", 72.0 - 5.0, true),
            ("\u{5D3}", 72.0 - 10.0 - 5.0, true),
        ],
    );
    let baselines: Vec<f64> = runs.iter().map(|run| run.baseline).collect();
    assert!(
        near(baselines[1] - baselines[0], 10.0) && near(baselines[2] - baselines[1], 14.0),
        "{baselines:?}"
    );
}

/// Pages 61–62 and 802 do not say where a tab's aligned text stands in right-to-left text, so a
/// plain line holding one there is declined by name and set from the left margin in stored order,
/// as rich text's is.
#[test]
fn a_tab_in_right_to_left_plain_text_is_declined_by_name() {
    let (template, layout) = plain_in("he_IL", "tabDefault=\"0.5in\"", "\u{5D0}\t\u{5D1}");
    assert!(
        layout.declined.iter().any(|remark| remark
            .what
            .contains("holds a tab in text that flows right to left")),
        "{:?}",
        layout.declined
    );
    assert_eq!(named(&template, &layout, "P").text.len(), 2);
}
