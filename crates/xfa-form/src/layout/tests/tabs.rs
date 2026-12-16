//! Plain text's tabs (XFA 3.3 pages 61–64): a U+0009 aligns the group after it with the `para`'s
//! next stop, each expected value derived from the page named, in the fixed-pitch host's measures
//! (five points a character of the default ten-point font, a line ten points tall).

use super::{laid, named, near};
use crate::layout::{LeaderRule, TextRun};
use crate::rich_text::style::RuleStyle;

/// Each run's text, left edge and baseline against `expected`.
fn runs_are(runs: &[TextRun], expected: &[(&str, f64, f64)]) {
    let placed: Vec<(&str, f64, f64)> = runs
        .iter()
        .map(|run| (run.text.as_str(), run.x, run.baseline))
        .collect();
    assert_eq!(placed.len(), expected.len(), "{placed:?}");
    for (run, want) in placed.iter().zip(expected) {
        assert!(
            run.0 == want.0 && near(run.1, want.1) && near(run.2, want.2),
            "{placed:?} is not {expected:?}"
        );
    }
}

/// Example 2.16 (pages 62–63): `left 1in decimal 2.5in right 3.5in centre 4.5in`. A left stop puts
/// the group's left edge at 72; a decimal stop its first "." at 180, or, where it holds none, its
/// right edge ("1 Kg", 20 wide, from 160); a right stop its right edge at 252; a centre stop its
/// middle at 324. Each record is a line, its stops counted again from the margin.
#[test]
fn example_2_16s_stops_align_each_group_after_a_tab() {
    let (template, layout) = laid(
        "<draw name=\"T\" w=\"6in\" h=\"1in\">\
         <para tabStops=\"left 1in decimal 2.5in right 3.5in centre 4.5in\"/><value><text>\
         1\tSalt\t1 Kg\tbox\tiodized\n2\tKetchup\t1.5 Kg\tbottle\n3\tMargarine\t.5 Kg\ttub\tsoya\
         </text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "T").text,
        &[
            ("1", 0.0, 8.0),
            ("Salt", 72.0, 8.0),
            ("1 Kg", 160.0, 8.0),
            ("box", 237.0, 8.0),
            ("iodized", 306.5, 8.0),
            ("2", 0.0, 18.0),
            ("Ketchup", 72.0, 18.0),
            ("1.5 Kg", 175.0, 18.0),
            ("bottle", 222.0, 18.0),
            ("3", 0.0, 28.0),
            ("Margarine", 72.0, 28.0),
            (".5 Kg", 180.0, 28.0),
            ("tub", 237.0, 28.0),
            ("soya", 314.0, 28.0),
        ],
    );
}

/// Example 2.17 (page 63): `left leader(dots()) 1cm` fills the room before the stop with dots,
/// "1....abcd" and "2....efghij" — whole repetitions on the margin's grid, at 5, 10, 15 and 20,
/// the one at 25 not whole before the stop at 28.35.
#[test]
fn example_2_17s_dots_fill_the_room_before_the_stop() {
    let (template, layout) = laid(
        "<draw name=\"D\" w=\"6in\" h=\"1in\"><para tabStops=\"left leader(dots()) 1cm\"/>\
         <value><text>1\tabcd\n2\tefghij</text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "D").text,
        &[
            ("1", 0.0, 8.0),
            ("....", 5.0, 8.0),
            ("abcd", 28.346_456_7, 8.0),
            ("2", 0.0, 18.0),
            ("....", 5.0, 18.0),
            ("efghij", 28.346_456_7, 18.0),
        ],
    );
}

/// `tabDefault` sets a stop every interval from the left margin (page 61), and a paragraph's first
/// line starts `textIndent` in (page 58), from which its text reaches the next default stop; a
/// record without a tab in the same text is set as plain text always was.
#[test]
fn default_stops_recur_from_the_margin_past_the_indent() {
    let (template, layout) = laid(
        "<draw name=\"P\" w=\"6in\" h=\"1in\"><para tabDefault=\"1in\" textIndent=\"10pt\"/>\
         <value><text>ab\tc\nd</text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "P").text,
        &[("ab", 10.0, 8.0), ("c", 72.0, 8.0), ("d", 0.0, 18.0)],
    );
}

/// Example 2.17 (page 63) with its `dots()` replaced by each `rule(…)` page 64 defines — no
/// example in the chapter states a rule, so these are the clause's own example with the leader
/// the grammar allows in its place. A rule fills the whole room before the stop, from where "1"
/// ends at 5 to the stop at 28.35, as one run holding no text on the text's baseline ("Leader text
/// has the same baseline as the text that precedes and follows it"), carrying its style, its
/// thickness where stated ("2pt") and the room's distance from the margin. `double` is read as
/// `solid` ("may be rendered as solid") and `none` draws nothing ("equivalent to a leaderPattern
/// of `space()`").
#[test]
fn example_2_17_with_a_rule_fills_the_room_with_one_rule() {
    let stop = 28.346_456_7;
    for (leader, rule) in [
        ("rule(solid)", Some((RuleStyle::Solid, None))),
        ("rule(dashed 2pt)", Some((RuleStyle::Dashed, Some(2.0)))),
        ("rule(dotted)", Some((RuleStyle::Dotted, None))),
        ("rule(double)", Some((RuleStyle::Solid, None))),
        ("rule(none)", None),
    ] {
        let (template, layout) = laid(&format!(
            "<draw name=\"R\" w=\"6in\" h=\"1in\"><para tabStops=\"left leader({leader}) 1cm\"/>\
             <value><text>1\tabcd\n2\tefghij</text></value></draw>"
        ));
        assert_eq!(layout.declined, [], "{leader}");
        let runs = &named(&template, &layout, "R").text;
        let room = |baseline: f64| (("", 5.0, baseline), rule);
        let expected: Vec<((&str, f64, f64), _)> = match rule {
            Some(_) => vec![
                (("1", 0.0, 8.0), None),
                room(8.0),
                (("abcd", stop, 8.0), None),
                (("2", 0.0, 18.0), None),
                room(18.0),
                (("efghij", stop, 18.0), None),
            ],
            None => vec![
                (("1", 0.0, 8.0), None),
                (("abcd", stop, 8.0), None),
                (("2", 0.0, 18.0), None),
                (("efghij", stop, 18.0), None),
            ],
        };
        runs_are(
            runs,
            &expected.iter().map(|(run, _)| *run).collect::<Vec<_>>(),
        );
        for (run, (_, want)) in runs.iter().zip(&expected) {
            let want = want.map(|(style, thickness)| LeaderRule {
                style,
                thickness,
                from_margin: 5.0,
            });
            assert_eq!(run.rule, want, "{leader}: {run:?}");
            if run.rule.is_some() {
                assert!(near(run.advance, stop - 5.0), "{run:?}");
            }
        }
    }
}
