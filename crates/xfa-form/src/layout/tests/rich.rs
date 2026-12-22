//! Rich text laid out (pages 43–46, 61 and 217–220; chapter 27), each expected value from the
//! page named, in the fixed-pitch host's measures.

use super::{laid, laid_with, laid_with_in, named, near, sized};
use crate::layout::TextRun;
use crate::locale::LocaleSet;
use crate::template::LetterSpacing;
use crate::template::{Decoration, Line};
use crate::xml::parse;

const XHTML: &str = "xmlns=\"http://www.w3.org/1999/xhtml\"";

/// Each run's text, left edge and baseline.
fn placed(runs: &[TextRun]) -> Vec<(&str, f64, f64)> {
    runs.iter()
        .map(|run| (run.text.as_str(), run.x, run.baseline))
        .collect()
}

fn runs_are(runs: &[TextRun], expected: &[(&str, f64, f64)]) {
    let placed = placed(runs);
    assert_eq!(placed.len(), expected.len(), "{placed:?}");
    for (run, want) in placed.iter().zip(expected) {
        assert!(
            run.0 == want.0 && near(run.1, want.1) && near(run.2, want.2),
            "{placed:?} is not {expected:?}"
        );
    }
}

/// Page 45's Example 2.13: a field's default value of rich text, its family stated on the
/// paragraph and two words bold, laid out with the markup's formatting over the field's own
/// (page 45: the markup takes precedence). Chapter 27 compresses the white space between the
/// runs to one space (page 1194), so the line reads as page 46 prints it.
#[test]
fn example_2_13s_bold_words_are_set_bold_in_the_family_the_paragraph_names() {
    let (template, layout) = laid(&format!(
        "<field name=\"F\" w=\"4in\" h=\"4in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"font-family:'Courier Std'\">The<b> second </b>and \n\
         <b> fourth </b> \nwords are bold. \n</p></body></exData></value>\
         <ui><textEdit allowRichText=\"1\"/></ui></field>"
    ));
    assert_eq!(layout.declined, []);
    let field = named(&template, &layout, "F");
    let line: String = field.text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(line.trim_end(), "The second and fourth words are bold.");
    for run in &field.text {
        assert_eq!(run.font.typeface, "Courier Std");
        let bold = run.text.contains("second") || run.text.contains("fourth");
        assert_eq!(run.font.bold, bold, "{run:?}");
        // One line, its baseline the 10-point Courier's ascent below the top (page 58).
        assert!(near(run.baseline, 8.0), "{run:?}");
    }
    // Each run starts where the one before it ends.
    for pair in field.text.windows(2) {
        assert!(near(pair[1].x, pair[0].x + pair[0].advance), "{pair:?}");
    }
}

/// Page 220's Example 5.6: a draw of rich text, a word in italics, grows to its one line (Appendix
/// B, page 1514: a draw of text grows), the italic run beside the upright one.
#[test]
fn example_5_6s_draw_sets_its_italic_word_beside_the_rest() {
    let (template, layout) = laid(&format!(
        "<draw name=\"T\" w=\"4in\"><ui/><value><exData contentType=\"text/html\" \
         maxLength=\"0\"><body {XHTML} xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\" \
         xfa:APIVersion=\"1.4.4136.0\"><p>The Title of my \
         <span style=\"font-style:italic\">Document</span></p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "T");
    sized(draw, 288.0, 10.0);
    // Sixteen characters of 5 points, then the italic word.
    runs_are(
        &draw.text,
        &[("The Title of my ", 0.0, 8.0), ("Document", 80.0, 8.0)],
    );
    assert!(!draw.text[0].font.italic && draw.text[1].font.italic);
}

/// Each paragraph keeps its own alignment, size and colour (chapter 27, pages 1190 and 1201), and
/// page 61 adds the greater of one paragraph's space below and the next one's above between them,
/// a line as tall as its tallest font.
#[test]
fn paragraphs_keep_their_alignment_size_colour_and_spacing() {
    let (template, layout) = laid(&format!(
        "<draw name=\"P\" w=\"200pt\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p style=\"text-align:right;margin-bottom:6pt\">ab</p>\
         <p style=\"font-size:20pt;color:#ff0000;margin-top:4pt\">cd</p></body></exData></value>\
         </draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "P");
    // 10 for the first line, 6 between, 20 for the second.
    sized(draw, 200.0, 36.0);
    // The right-aligned line ends at the right edge; the second's baseline lies its 20-point
    // descent above its bottom.
    runs_are(&draw.text, &[("ab", 190.0, 8.0), ("cd", 0.0, 32.0)]);
    assert!(near(draw.text[1].font.size, 20.0));
    assert_eq!(draw.text[1].font.colour, [255, 0, 0]);
    assert_eq!(draw.text[0].font.colour, [0, 0, 0]);
}

/// UAX #14 section 5.4 and XFA 3.3 page 66 in rich text: the hyphenation mark a soft hyphen shows
/// where the line breaks after it is set in the run that holds the soft hyphen (ADR 7981), and a
/// soft hyphen ending a run the line does not break after shows nothing.
#[test]
fn a_soft_hyphen_shows_its_mark_in_its_own_run() {
    let (template, layout) = laid(&format!(
        "<draw name=\"S\" w=\"40pt\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p>Sil<b>ben\u{AD}</b>trennung Wort<i>\u{AD}</i>teil</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "S");
    let texts: Vec<&str> = draw.text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(texts, ["Sil", "ben-", "trennung", "Wort", "teil"]);
}

/// Page 58's line breaking measures each run in its own font: a larger word moves to the next
/// line where the smaller text around it would have fitted, and the line holding it is as tall
/// as it (page 61). The white space a broken line ends in is not drawn (CSS 2.1 section 16.6.1).
#[test]
fn a_line_is_broken_by_each_runs_own_measure() {
    let (template, layout) = laid(&format!(
        "<draw name=\"W\" w=\"40pt\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p>aa <span style=\"font-size:20pt\">bbb</span> cc</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "W");
    runs_are(
        &draw.text,
        &[("aa", 0.0, 8.0), ("bbb", 0.0, 26.0), ("cc", 0.0, 38.0)],
    );
    sized(draw, 40.0, 40.0);
}

/// Page 1208's Examples 27.29 and 27.30: each span's `text-decoration` travels with its run for
/// the host to draw — an underline, a line through and an underline together, and a double
/// underline broken at word boundaries — and the text around them carries none. A line broken
/// inside an underlined span ends at its last character: the white space it ends in is not drawn
/// (CSS 2.1 section 16.6.1), so no underline reaches past the word.
#[test]
fn a_decoration_travels_with_its_run() {
    let (template, layout) = laid(&format!(
        "<draw name=\"D\" w=\"4in\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p>The <span style=\"text-decoration:underline\">second</span> and \
         <span style=\"text-decoration:line-through underline\">fourth</span> \
         <span style=\"text-decoration:double word\">two words</span></p></body></exData>\
         </value></draw>\
         <draw name=\"B\" y=\"1in\" w=\"30pt\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p><span style=\"text-decoration:underline\">aaa bbb</span></p></body>\
         </exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let decorated = |name: &str| -> Vec<(String, Decoration)> {
        named(&template, &layout, name)
            .text
            .iter()
            .map(|run| (run.text.clone(), run.decoration))
            .collect()
    };
    let plain = Decoration::default();
    let line = |count, by_word| Line { count, by_word };
    let under = |underline| Decoration {
        underline,
        ..Decoration::default()
    };
    assert_eq!(
        decorated("D"),
        [
            ("The ".to_owned(), plain),
            ("second".to_owned(), under(line(1, false))),
            (" and ".to_owned(), plain),
            (
                "fourth".to_owned(),
                Decoration {
                    underline: line(1, false),
                    line_through: line(1, false),
                    ..Decoration::default()
                }
            ),
            (" ".to_owned(), plain),
            ("two words".to_owned(), under(line(2, true))),
        ]
    );
    assert_eq!(
        decorated("B"),
        [
            ("aaa".to_owned(), under(line(1, false))),
            ("bbb".to_owned(), under(line(1, false))),
        ]
    );
}

/// Pages 742 to 744: a `font`'s `underline`, `lineThrough` and `overline` count the lines drawn
/// with its text, and each period says whether they are "interrupted at word breaks". A caption
/// and rich text take their font's too, until the markup's `text-decoration` stands in its place
/// (page 45), `none` clearing it.
#[test]
fn a_font_s_lines_are_on_its_runs() {
    let font = "<font underline=\"2\" underlinePeriod=\"word\" lineThrough=\"1\" overline=\"1\"/>";
    let (template, layout) = laid(&format!(
        "<draw name=\"D\" w=\"4in\">{font}<value><text>two words</text></value></draw>\
         <draw name=\"R\" y=\"1in\" w=\"4in\">{font}<value><exData contentType=\"text/html\">\
         <body {XHTML}><p>as <span style=\"text-decoration:none\">bare</span></p></body>\
         </exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let decorated = |name: &str| -> Vec<(String, Decoration)> {
        named(&template, &layout, name)
            .text
            .iter()
            .map(|run| (run.text.clone(), run.decoration))
            .collect()
    };
    let line = |count, by_word| Line { count, by_word };
    let own = Decoration {
        underline: line(2, true),
        line_through: line(1, false),
        overline: line(1, false),
    };
    assert_eq!(decorated("D"), [("two words".to_owned(), own)]);
    assert_eq!(
        decorated("R"),
        [
            ("as ".to_owned(), own),
            (
                "bare".to_owned(),
                Decoration {
                    overline: line(1, false),
                    ..Decoration::default()
                }
            ),
        ]
    );
}

/// Page 744's `all`: "The rendered line extends across word breaks". A spread line replaces its
/// white space by a blank region (page 59), so the region is a run of no text that carries the
/// line from one word's end to the next word's start, in plain text and in rich text; a `word`
/// period has none.
#[test]
fn an_unbroken_line_crosses_a_spread_line_s_blank_regions() {
    let draw = |name: &str, y: u8, period: &str, value: &str| {
        format!(
            "<draw name=\"{name}\" y=\"{y}in\" w=\"2in\"><font underline=\"1\" \
             underlinePeriod=\"{period}\"/><para hAlign=\"justifyAll\"/>\
             <value>{value}</value></draw>"
        )
    };
    let plain = "<text>aaa bbb</text>";
    let rich =
        format!("<exData contentType=\"text/html\"><body {XHTML}><p>aaa bbb</p></body></exData>");
    let (template, layout) = laid(
        &[
            draw("P", 0, "all", plain),
            draw("R", 1, "all", &rich),
            draw("W", 2, "word", plain),
            draw("X", 3, "word", &rich),
        ]
        .concat(),
    );
    assert_eq!(layout.declined, []);
    for name in ["P", "R"] {
        let runs = &named(&template, &layout, name).text;
        let texts: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(texts, ["aaa", "", "bbb"], "{name}");
        for pair in runs.windows(2) {
            let [before, after] = pair else {
                panic!("two runs")
            };
            assert!(near(before.x + before.advance, after.x), "{name}");
        }
        for run in runs {
            assert_eq!(run.decoration.underline.count, 1, "{name}");
        }
        assert!(near(runs[2].x + runs[2].advance, 144.0), "{name}");
    }
    for name in ["W", "X"] {
        let runs = &named(&template, &layout, name).text;
        let texts: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(texts, ["aaa", "bbb"], "{name}");
    }
}

/// Page 222's Example 5.9, its reference written as a same-document URI: the hidden field's value
/// 52981.89 is inserted where the span stands, formatted by its picture `s$zz,zz9.99` (page 221)
/// as page 164's Rule 3 displays it, so the line reads as page 222 prints it. A SOM expression, a URI outside the document and an id no
/// container states are each declined by name and insert nothing (page 1222).
#[test]
fn an_embedded_field_inserts_its_formatted_value() {
    let embed = |name: &str, y: &str, kind: &str, reference: &str| {
        format!(
            "<field name=\"{name}\" y=\"{y}\" w=\"6in\"><value><exData contentType=\"text/html\">\
             <body {XHTML} xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><p>You owe us \
             <span xfa:embedType=\"{kind}\" xfa:embed=\"{reference}\" \
             xfa:embedMode=\"formatted\"/>! Please pay by then.</p></body>\
             </exData></value><ui><textEdit allowRichText=\"1\"/></ui></field>"
        )
    };
    // Page 158 has a form carry its locales resolved: the picture's currency symbol, grouping
    // separator and radix are en_US's.
    let locales = "<localeSet><locale name=\"en_US\"><numberSymbols>\
                   <numberSymbol name=\"decimal\">.</numberSymbol>\
                   <numberSymbol name=\"grouping\">,</numberSymbol>\
                   <numberSymbol name=\"minus\">-</numberSymbol></numberSymbols>\
                   <currencySymbols><currencySymbol name=\"symbol\">$</currencySymbol>\
                   </currencySymbols></locale></localeSet>";
    let tree = parse(locales.as_bytes()).expect("well formed");
    let (template, layout) = laid_with_in(
        "",
        &format!(
            "{}{}{}{}<field name=\"AMOUNT_OWING\" id=\"owing\" presence=\"hidden\">\
             <ui><numericEdit/></ui><value><decimal/></value><format>\
             <picture>s$zz,zz9.99</picture></format></field>",
            embed("NOTICE", "0in", "uri", "#owing"),
            embed("S", "1in", "som", "AMOUNT_OWING"),
            embed("U", "2in", "uri", "http://example.org/owing"),
            embed("I", "3in", "uri", "#nowhere"),
        ),
        "<A><AMOUNT_OWING>52981.89</AMOUNT_OWING></A>",
        &LocaleSet::read(Some((&tree, 0)), None),
    );
    let line = |name: &str| -> String {
        named(&template, &layout, name)
            .text
            .iter()
            .map(|run| run.text.as_str())
            .collect()
    };
    assert_eq!(line("NOTICE"), "You owe us $52,981.89! Please pay by then.");
    assert_eq!(line("S"), "You owe us ! Please pay by then.");
    let said = |object: &str, words: &str| {
        layout
            .declined
            .iter()
            .any(|remark| remark.object == object && remark.what.contains(words))
    };
    assert!(said("S", "SOM expression"), "{:?}", layout.declined);
    assert!(said("U", "outside the document"), "{:?}", layout.declined);
    assert!(said("I", "no container"), "{:?}", layout.declined);
    assert!(
        !layout
            .declined
            .iter()
            .any(|remark| remark.object == "NOTICE"),
        "{:?}",
        layout.declined
    );
}

/// Page 1199's *Baseline Adjustment*, after Example 27.17: a run is "raised for a positive
/// measurement or lowered for a negative measurement in relation to the calculated baseline for
/// the surrounding line of text", its size unchanged, and page 1191 derives the line's spacing
/// "from the tallest object on any given line" (ADR 8133). In the fixed-pitch host a 10-point
/// run reaches 8 above its baseline and 2 below. The first line's run lowered by 3 reaches 5
/// below, so the line is 13 tall, its baseline 8 down and the lowered run's 11; the second's
/// raised by 3 reaches 11 above, so its baseline lies 11 below the line's top at 24 and the
/// raised run's at 21. Page 1205's `sup` raises by 31% of the 10 points and sets 66% of them:
/// 5.28 above its own baseline, 3.1 above the line's, so that line's baseline lies 8.38 down.
#[test]
fn a_raised_or_lowered_run_sits_on_its_own_baseline() {
    let (template, layout) = laid(&format!(
        "<draw name=\"V\" w=\"4in\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p>a <span style=\"vertical-align:-3pt\">low</span> b<br/>c \
         <span style=\"vertical-align:+3pt\">high</span> d</p></body></exData></value></draw>\
         <draw name=\"S\" y=\"1in\" w=\"4in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p>x<sup>3</sup></p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "V");
    runs_are(
        &draw.text,
        &[
            ("a ", 0.0, 8.0),
            ("low", 10.0, 11.0),
            (" b", 25.0, 8.0),
            ("c ", 0.0, 24.0),
            ("high", 10.0, 21.0),
            (" d", 30.0, 24.0),
        ],
    );
    // Page 1199: "The font size of the text is not affected."
    assert!(draw.text.iter().all(|run| near(run.font.size, 10.0)));
    sized(draw, 288.0, 26.0);
    let sup = named(&template, &layout, "S");
    // The draw lies an inch down the page.
    runs_are(&sup.text, &[("x", 0.0, 80.38), ("3", 5.0, 77.28)]);
    assert!(near(sup.text[1].font.size, 6.6));
    sized(sup, 288.0, 10.38);
}

/// Page 643: a caption's `value` "encloses a single unit of data content", and an `exData` of
/// `text/html` there is rich text (page 708), set over the caption's own `font` and `para` as a
/// draw's is (pages 43 and 45, ADR 8134). Beside the content in a 30-point `reserve` (page 644)
/// "ab " and the bold "cd" stand on one line, 8 down, and the content starts at 30. Above it, a
/// 20-point paragraph makes the caption's region 20 tall, its run's baseline 16 down, and the
/// content's line starts below the region, its baseline at 28. A caption holding an element the
/// `value` grammar does not list is declined by name.
#[test]
fn a_caption_of_rich_text_is_set_in_its_region() {
    let (template, layout) = laid(&format!(
        "<draw name=\"L\" w=\"100pt\"><caption placement=\"left\" reserve=\"30pt\"><value>\
         <exData contentType=\"text/html\"><body {XHTML}><p>ab <b>cd</b></p></body></exData>\
         </value></caption><value><text>x</text></value></draw>\
         <draw name=\"T\" y=\"1in\" w=\"100pt\"><caption placement=\"top\"><value>\
         <exData contentType=\"text/html\"><body {XHTML}><p style=\"font-size:20pt\">T</p>\
         </body></exData></value></caption><value><text>x</text></value></draw>\
         <draw name=\"G\" y=\"3in\" w=\"100pt\"><caption><value><frame/></value></caption>\
         <value><text>x</text></value></draw>"
    ));
    let said = |object: &str| -> Vec<&str> {
        layout
            .declined
            .iter()
            .filter(|remark| remark.object == object)
            .map(|remark| remark.what)
            .collect()
    };
    assert_eq!(said("L"), Vec::<&str>::new());
    assert_eq!(said("T"), Vec::<&str>::new());
    assert!(
        said("G").iter().any(|what| what.contains("does not list")),
        "{:?}",
        layout.declined
    );
    let left = named(&template, &layout, "L");
    runs_are(
        &left.text,
        &[("ab ", 0.0, 8.0), ("cd", 15.0, 8.0), ("x", 30.0, 8.0)],
    );
    assert!(!left.text[0].font.bold && left.text[1].font.bold);
    sized(left, 100.0, 10.0);
    let top = named(&template, &layout, "T");
    // The draw lies an inch down the page.
    runs_are(&top.text, &[("T", 0.0, 88.0), ("x", 0.0, 100.0)]);
    assert!(near(top.text[0].font.size, 20.0));
    sized(top, 100.0, 30.0);
}

/// Page 643: an inline caption "appears inline with, and prior to, the text content", rich text
/// as plain (ADR 8175). A caption of two paragraphs, the second's last letter bold, ends on the
/// content's first line: "Name" above, "N" and the bold "o" on the content's baseline, and the
/// content beginning where they end — the plain caption's places, the field as tall as both lines.
#[test]
fn an_inline_caption_of_rich_text_ends_on_the_content_s_first_line() {
    let (template, layout) = laid_with(
        "",
        &format!(
            "<field name=\"M\" x=\"0\" y=\"0\"><font size=\"10pt\"/><caption \
             placement=\"inline\"><font size=\"10pt\"/><value><exData contentType=\"text/html\">\
             <body {XHTML}><p>Name</p><p>N<b>o</b></p></body></exData></value></caption></field>"
        ),
        "<A><M>abc</M></A>",
    );
    assert_eq!(layout.declined, []);
    let field = named(&template, &layout, "M");
    // "Name" is 20 wide, "No" 10 and "abc" 15, each line 10 tall in the test's metrics.
    sized(field, 25.0, 20.0);
    runs_are(
        &field.text,
        &[
            ("Name", 0.0, 8.0),
            ("N", 0.0, 18.0),
            ("o", 5.0, 18.0),
            ("abc", 10.0, 18.0),
        ],
    );
    assert!(field.text[2].font.bold && !field.text[1].font.bold);
}

/// What chapter 27 admits and this layout does not set is declined by name and not drawn as
/// though it were plain text: pair kerning (page 1203), rich text a
/// field takes from its data (pages 218–219: the markup is in the XML Data DOM), and markup that
/// holds a reference no entity defines, which is not well formed (pages 217 and 220).
#[test]
fn what_rich_text_does_not_set_is_declined_by_name() {
    let (_, layout) = laid_with(
        "",
        &format!(
            "<draw name=\"K\" y=\"3in\" w=\"2in\"><value><exData contentType=\"text/html\">\
             <body {XHTML}><p style=\"kerning-mode:pair\">k</p></body></exData></value></draw>\
             <draw name=\"M\" y=\"1in\" w=\"2in\"><value><exData contentType=\"text/html\">\
             <body {XHTML}><p>a &copy; b</p></body></exData></value></draw>\
             <field name=\"D\" y=\"2in\" w=\"2in\"><value><exData contentType=\"text/html\">\
             <body {XHTML}><p>default</p></body></exData></value></field>"
        ),
        "<A><D>from the data</D></A>",
    );
    let said = |object: &str, words: &str| {
        layout
            .declined
            .iter()
            .any(|remark| remark.object == object && remark.what.contains(words))
    };
    assert!(said("M", "not well-formed"), "{:?}", layout.declined);
    assert!(said("D", "from its data"), "{:?}", layout.declined);
    // Pair kerning (page 1203) is said once, by its own name.
    assert!(said("K", "kerns"), "{:?}", layout.declined);
    assert!(!said("K", "chapter 27 names"), "{:?}", layout.declined);
}

/// Example 27.26 (page 1206): `tab-interval:0.5in` sets a default stop every 36 points, and
/// `xfa-tab-count` advances by that many stops from where the text has reached — "A " ends at
/// 10, two stops on is 72; "B " ends at 82, one stop on is 108.
#[test]
fn example_27_26s_tab_count_advances_by_default_stops() {
    let (template, layout) = laid(&format!(
        "<draw name=\"T\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"tab-interval:0.5in\">A \n<span style=\"xfa-tab-count:2\" />B \n\
         <span style=\"xfa-tab-count:1\" />C</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "T").text,
        &[("A", 0.0, 8.0), ("B", 72.0, 8.0), ("C", 108.0, 8.0)],
    );
}

/// Examples 27.27 and 27.28 (page 1207): left stops place a name's left edge at the stop, a
/// `br` restarts the cursor at the margin; a decimal stop puts the radix character's left edge at
/// the stop ("left-aligned with the tab stop position") and the right edge of a number without
/// one there.
#[test]
fn examples_27_27_and_27_28s_left_and_decimal_stops() {
    let (template, layout) = laid(&format!(
        "<draw name=\"L\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"tab-stops:left 0.5in left 2in\">\
         <span style=\"xfa-tab-count:1\" />Charles <span style=\"xfa-tab-count:1\" />Porter<br />\
         <span style=\"xfa-tab-count:1\" />Alice <span style=\"xfa-tab-count:1\" />Crawford</p>\
         </body></exData></value></draw>\
         <draw name=\"D\" y=\"2in\" w=\"6in\" h=\"2in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"font-family:courier;tab-stops:decimal 0.5in\">\
         <span style=\"xfa-tab-count:1\" />1.2345<br /><span style=\"xfa-tab-count:1\" />99<br />\
         <span style=\"xfa-tab-count:1\" />-.033<br />\
         <span style=\"xfa-tab-count:1\" />$ 17.60 plus tax</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "L").text,
        &[
            ("Charles", 36.0, 8.0),
            ("Porter", 144.0, 8.0),
            ("Alice", 36.0, 18.0),
            ("Crawford", 144.0, 18.0),
        ],
    );
    // Five points a character: the radix after one, none, nothing and four characters.
    runs_are(
        &named(&template, &layout, "D").text,
        &[
            ("1.2345", 31.0, 152.0),
            ("99", 26.0, 162.0),
            ("-.033", 31.0, 172.0),
            ("$ 17.60 plus tax", 16.0, 182.0),
        ],
    );
}

/// Example 2.17 (page 63) as `xfa-tab-stops`, which shares its grammar (page 1208): the room
/// before a left stop 1cm in is filled with dots, whole repetitions on the margin's grid, "1....
/// abcd"; a right stop puts the text's right edge at it and a centre stop its middle; and a
/// stop the `para` states serves rich text that states none (page 1206: the container-level
/// counterpart).
#[test]
fn a_leader_fills_the_room_and_right_and_centre_stops_place_their_edges() {
    let (template, layout) = laid(&format!(
        "<draw name=\"Dots\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"xfa-tab-stops:left leader(dots()) 1cm\">1<span \
         style=\"xfa-tab-count:1\" />abcd</p></body></exData></value></draw>\
         <draw name=\"RC\" y=\"1in\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"tab-stops:right 2in center 4in\"><span \
         style=\"xfa-tab-count:1\" />right<span style=\"xfa-tab-count:1\" />mid</p></body>\
         </exData></value></draw>\
         <draw name=\"P\" y=\"2in\" w=\"6in\" h=\"1in\"><para tabDefault=\"1in\"/><value>\
         <exData contentType=\"text/html\"><body {XHTML}><p>a<span \
         style=\"xfa-tab-count:1\" />b</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    // 1cm is 28.35 points: dots at 5, 10, 15 and 20, the one at 25 not whole before the stop.
    runs_are(
        &named(&template, &layout, "Dots").text,
        &[
            ("1", 0.0, 8.0),
            ("....", 5.0, 8.0),
            ("abcd", 28.346_456_7, 8.0),
        ],
    );
    runs_are(
        &named(&template, &layout, "RC").text,
        &[("right", 119.0, 80.0), ("mid", 280.5, 80.0)],
    );
    runs_are(
        &named(&template, &layout, "P").text,
        &[("a", 0.0, 152.0), ("b", 72.0, 152.0)],
    );
}

/// A rule leader in rich text (page 1208 sends `xfa-tab-stops` to page 63's grammar): the room
/// from where "1" ends at 5 to the stop at 72 is one run holding no text, on the text's baseline,
/// carrying the rule, a thickness of "0.1em" taken against the run's 10-point font (page 64: "a
/// relative measurement").
#[test]
fn a_rule_leader_fills_its_room_in_rich_text() {
    let (template, layout) = laid(&format!(
        "<draw name=\"R\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"xfa-tab-stops:left leader(rule(dotted 0.1em)) 1in\">1<span \
         style=\"xfa-tab-count:1\" />a</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let runs = &named(&template, &layout, "R").text;
    runs_are(runs, &[("1", 0.0, 8.0), ("", 5.0, 8.0), ("a", 72.0, 8.0)]);
    let rule = runs
        .get(1)
        .and_then(|run| run.rule)
        .expect("the room carries the rule");
    assert_eq!(rule.style, crate::rich_text::style::RuleStyle::Dotted);
    assert!(
        rule.thickness.is_some_and(|thickness| near(thickness, 1.0)),
        "{rule:?}"
    );
    assert!(near(rule.from_grid, 5.0), "{rule:?}");
    assert!(runs.get(1).is_some_and(|run| near(run.advance, 67.0)));
}

/// Page 708: "When no data content is provided, the data content may be interpreted as
/// representing a null value", so a field whose `exData` of `text/html` is empty, and whose data
/// does not fill it, shows nothing and declines nothing.
#[test]
fn an_empty_ex_data_is_a_null_value() {
    let (template, layout) = laid(
        "<field name=\"F\" w=\"4in\" h=\"1in\"><value><exData contentType=\"text/html\"/></value>\
         <ui><textEdit multiLine=\"1\"/></ui></field>",
    );
    assert_eq!(layout.declined, []);
    assert_eq!(named(&template, &layout, "F").text, []);
}

/// Page 708: an `exData` of `text/plain` is "\[u]nadorned text", so a field holding one shows it
/// as it shows a `text` value: the default page 182 initialises the field with.
#[test]
fn an_ex_data_of_plain_text_is_set_as_plain_text() {
    let (template, layout) = laid(
        "<field name=\"F\" w=\"4in\" h=\"1in\"><value><exData contentType=\"text/plain\">\
         a &lt;b&gt; plain line</exData></value><ui><textEdit/></ui></field>",
    );
    assert_eq!(layout.declined, []);
    let field = named(&template, &layout, "F");
    let line: String = field.text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(line.trim_end(), "a <b> plain line");
    assert!(field.text.iter().all(|run| !run.font.bold));
}

/// Page 708 defines `text/plain` and leaves "other text types" implementation-defined: an
/// `exData` of `text/xml` with content is declined by name, and nothing is drawn in its place.
#[test]
fn an_ex_data_of_another_type_is_declined_by_name() {
    let (template, layout) = laid(
        "<field name=\"F\" w=\"4in\" h=\"1in\"><value><exData contentType=\"text/xml\">\
         <a>words</a></exData></value><ui><textEdit/></ui></field>",
    );
    let declined: Vec<_> = layout
        .declined
        .iter()
        .map(|remark| remark.object.as_str())
        .collect();
    assert_eq!(declined, ["F"]);
    assert!(
        layout.declined[0]
            .what
            .contains("neither text/plain nor text/html")
    );
    assert_eq!(named(&template, &layout, "F").text, []);
}

/// Page 59's `justifyAll` and page 60's `justify`, which page 1190 gives chapter 27's
/// `text-align`: each line but the paragraph's last is spread by one blank region per breaking
/// space between its units until it fills the region; `justify-all` spreads the last line too.
/// In the fixed-pitch host a two-letter unit is 10 points, so the 72-point line "aa bb cc dd ee"
/// has 22 points for its four blanks, 5.5 each.
#[test]
fn a_justified_paragraph_spreads_every_line_but_its_last() {
    for (align, last) in [
        ("justify", [("ff gg", 0.0, 18.0)].as_slice()),
        (
            "justify-all",
            [("ff", 0.0, 18.0), ("gg", 62.0, 18.0)].as_slice(),
        ),
    ] {
        let (template, layout) = laid(&format!(
            "<draw name=\"J\" w=\"1in\" h=\"1in\"><value><exData contentType=\"text/html\">\
             <body {XHTML}><p style=\"text-align:{align}\">aa bb cc dd ee ff gg</p></body>\
             </exData></value></draw>"
        ));
        assert_eq!(layout.declined, [], "{align}");
        let mut expected = vec![
            ("aa", 0.0, 8.0),
            ("bb", 15.5, 8.0),
            ("cc", 31.0, 8.0),
            ("dd", 46.5, 8.0),
            ("ee", 62.0, 8.0),
        ];
        expected.extend_from_slice(last);
        runs_are(&named(&template, &layout, "J").text, &expected);
    }
}

/// A run's style ends inside a unit without cutting it: "a<b>b</b>" stays one unit of two runs,
/// moved together, and the only blank lies before "cc" (page 59: blank regions are "one per
/// breaking whitespace character").
#[test]
fn a_justified_unit_keeps_its_runs_together() {
    let (template, layout) = laid(&format!(
        "<draw name=\"J\" w=\"1in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"text-align:justify-all\">a<b>b</b> cc</p></body>\
         </exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "J").text,
        &[("a", 0.0, 8.0), ("b", 5.0, 8.0), ("cc", 62.0, 8.0)],
    );
}

/// Examples 27.31 to 27.33 laid out by *List Layout* (page 1218): a list's content starts one
/// single list indent (0.5 in, 36 points) in for each list it is nested in, and its item tag is
/// right aligned the tag gap (6 points) short of that. In the fixed-pitch host the disc "•" is 5
/// points wide and "1." 10, so a top-level bullet starts at 25 and a number at 20; the nested
/// unordered list of Example 27.33 starts its content at 72 and its disc at 61, and the ordered
/// list's numbering goes on after it.
#[test]
fn examples_27_31_to_27_33s_lists_are_indented_and_tagged() {
    let laid_list = |list: &str| {
        let (template, layout) = laid(&format!(
            "<draw name=\"L\" w=\"4in\" h=\"2in\"><value><exData contentType=\"text/html\">\
             <body {XHTML}>{list}</body></exData></value></draw>"
        ));
        assert_eq!(layout.declined, [], "{list}");
        named(&template, &layout, "L").text.clone()
    };
    runs_are(
        &laid_list("<ul><li>One</li><li>Two</li><li>Three</li></ul>"),
        &[
            ("\u{2022}", 25.0, 8.0),
            ("One", 36.0, 8.0),
            ("\u{2022}", 25.0, 18.0),
            ("Two", 36.0, 18.0),
            ("\u{2022}", 25.0, 28.0),
            ("Three", 36.0, 28.0),
        ],
    );
    runs_are(
        &laid_list("<ol><li>First</li><li>Second</li><li>Third</li></ol>"),
        &[
            ("1.", 20.0, 8.0),
            ("First", 36.0, 8.0),
            ("2.", 20.0, 18.0),
            ("Second", 36.0, 18.0),
            ("3.", 20.0, 28.0),
            ("Third", 36.0, 28.0),
        ],
    );
    let nested = laid_list(
        "<ol><li>Apple</li><li>Orange</li><li>Grape</li><ul><li>Strawberry</li>\
         <li>Banana</li></ul><li>Pomegranate</li><li>Peach</li></ol>",
    );
    let lines: Vec<(&str, f64)> = nested
        .iter()
        .map(|run| (run.text.as_str(), run.x))
        .collect();
    assert_eq!(
        lines,
        [
            ("1.", 20.0),
            ("Apple", 36.0),
            ("2.", 20.0),
            ("Orange", 36.0),
            ("3.", 20.0),
            ("Grape", 36.0),
            ("\u{2022}", 61.0),
            ("Strawberry", 72.0),
            ("\u{2022}", 61.0),
            ("Banana", 72.0),
            ("4.", 20.0),
            ("Pomegranate", 36.0),
            ("5.", 20.0),
            ("Peach", 36.0),
        ]
    );
}

/// Page 1214's table for lists: `text-indent` "is ignored for list items", whether the markup or the
/// `para` states it, and a paragraph in no list keeps its own.
#[test]
fn a_list_item_takes_no_first_line_indent() {
    let first = |para: &str, inside: &str| {
        let (template, layout) = laid(&format!(
            "<draw name=\"L\" w=\"4in\" h=\"2in\">{para}<value><exData contentType=\"text/html\">\
             <body {XHTML}>{inside}</body></exData></value></draw>"
        ));
        assert_eq!(layout.declined, []);
        let runs = &named(&template, &layout, "L").text;
        runs.iter().find(|run| run.text == "a").map(|run| run.x)
    };
    let para = "<para textIndent=\"20pt\"/>";
    assert_eq!(
        first("", "<ol><li style=\"text-indent:20pt\">a</li></ol>"),
        Some(36.0)
    );
    assert_eq!(first(para, "<ol><li>a</li></ol>"), Some(36.0));
    assert_eq!(first(para, "<p>a</p>"), Some(20.0));
}

/// Page 1214: "the effective left margin of the list item content is 3mm" where its list states
/// 5 mm, the list's indent beneath it; and page 45 makes the markup's formatting "take precedence
/// over formatting specifications in the containing element", so a margin or an indent it states,
/// zero among them, stands in the `para`'s place.
#[test]
fn the_innermost_margin_is_the_one_a_paragraph_is_set_at() {
    let at = |para: &str, inside: &str| {
        let (template, layout) = laid(&format!(
            "<draw name=\"L\" w=\"4in\" h=\"2in\"><para {para}/><value>\
             <exData contentType=\"text/html\">{inside}</exData></value></draw>"
        ));
        assert_eq!(layout.declined, [], "{inside}");
        let runs = &named(&template, &layout, "L").text;
        let run = runs.iter().find(|run| run.text == "a").expect("the text");
        run.x
    };
    let body = |inside: &str| format!("<body {XHTML}>{inside}</body>");
    let three = 3.0 * 72.0 / 25.4;
    let list = "<ol style=\"margin-left:5mm\"><li style=\"margin-left:3mm\">a</li></ol>";
    for (para, inside, want) in [
        ("", body(list), 36.0 + three),
        ("marginLeft=\"9pt\"", body(list), 36.0 + three),
        ("marginLeft=\"9pt\"", body("<p>a</p>"), 9.0),
        (
            "marginLeft=\"9pt\"",
            body("<p style=\"margin-left:0pt\">a</p>"),
            0.0,
        ),
        (
            "textIndent=\"9pt\"",
            body("<p style=\"text-indent:0pt\">a</p>"),
            0.0,
        ),
        (
            "",
            format!(
                "<body {XHTML} style=\"margin-left:7pt\"><p style=\"margin-left:4pt\">a</p></body>"
            ),
            4.0,
        ),
        (
            "",
            format!("<html {XHTML}><body style=\"margin-left:7pt\"><p>a</p></body></html>"),
            7.0,
        ),
    ] {
        let got = at(para, &inside);
        assert!(near(got, want), "{inside} under {para}: {got}, not {want}");
    }
}

/// Page 1197's Example 27.14 states `text-valign` on a paragraph: one 10-point line in the middle
/// of a 30-point draw has its baseline 8 points below the 10 above it.
#[test]
fn example_27_14s_paragraph_is_aligned_vertically() {
    let (template, layout) = laid(&format!(
        "<draw name=\"V\" w=\"4in\" h=\"30pt\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p style=\"text-valign:middle\">a</p></body></exData></value></draw>"
    ));
    runs_are(&named(&template, &layout, "V").text, &[("a", 0.0, 18.0)]);
}

/// Example 27.34 (page 1218): text inside a list that is in no item aligns with the items'
/// content ("Both list item and non-list-item content align at this position"), the list's own
/// left margin (0.3 in) beneath its indent; and an item outside any list has "minimal list indent",
/// room for its tag and the tag gap alone (page 1217).
#[test]
fn example_27_34s_content_outside_an_item_and_an_item_outside_a_list() {
    let (template, layout) = laid(&format!(
        "<draw name=\"L\" w=\"4in\" h=\"2in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><ol style=\"margin-left:0.3in\"><li>First</li>No list item\
         <li>Second</li></ol><li>Alone</li></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let lines: Vec<(&str, f64)> = named(&template, &layout, "L")
        .text
        .iter()
        .map(|run| (run.text.as_str(), run.x))
        .collect();
    let content = 0.3 * 72.0 + 36.0;
    assert_eq!(lines.len(), 7, "{lines:?}");
    for (at, (text, x)) in [
        ("1.", content - 16.0),
        ("First", content),
        ("No list item", content),
        ("2.", content - 16.0),
        ("Second", content),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(lines[at].0 == text && near(lines[at].1, x), "{lines:?}");
    }
    // The disc's 5 points and the gap's 6 are the whole indent: the tag at the margin.
    assert!(
        lines[5].0 == "\u{2022}" && near(lines[5].1, 0.0),
        "{lines:?}"
    );
    assert!(
        lines[6].0 == "Alone" && near(lines[6].1, 5.0 + 6.0),
        "{lines:?}"
    );
}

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

/// A draw of rich text in `locale`, one inch wide, holding `body`'s XHTML.
fn rich_in(locale: &str, body: &str) -> (crate::template::Template, crate::layout::Layout) {
    laid(&format!(
        "<draw name=\"R\" w=\"1in\" h=\"1in\" locale=\"{locale}\"><value><exData \
         contentType=\"text/html\"><body {XHTML}>{body}</body></exData></value></draw>"
    ))
}

/// Page 57: a draw whose locale is Hebrew flows right to left, its line starting at the right
/// margin (page 58) and aligned there where no alignment is stated (page 282); a Latin phrase
/// inside it keeps its own order, a segment of its own placed by UAX #9 between the Hebrew words
/// before and after it, the first of which lies rightmost. Each Hebrew run is held in stored order
/// and marked right to left, which the host draws from its right end.
#[test]
fn page_57s_paragraph_flows_from_the_right_and_keeps_a_latin_phrase_in_order() {
    let (template, layout) = rich_in("he_IL", "<p>\u{5D0}\u{5D1} \u{5D2}\u{5D3}</p>");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "R").text,
        &[("\u{5D0}\u{5D1} \u{5D2}\u{5D3}", 72.0 - 25.0, true)],
    );
    let (template, layout) = rich_in("he_IL", "<p>\u{5D0}\u{5D1} cd \u{5D2}\u{5D3}</p>");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "R").text,
        &[
            (" \u{5D2}\u{5D3}", 32.0, true),
            ("cd", 47.0, false),
            ("\u{5D0}\u{5D1} ", 57.0, true),
        ],
    );
    // Stated alignment is kept: `left` is the left edge in either direction (page 59).
    let (template, layout) = rich_in(
        "he_IL",
        "<p style=\"text-align:left\">\u{5D0}\u{5D1} \u{5D2}\u{5D3}</p>",
    );
    directed_are(
        &named(&template, &layout, "R").text,
        &[("\u{5D0}\u{5D1} \u{5D2}\u{5D3}", 0.0, true)],
    );
}

/// A left-to-right paragraph (the prevailing `en_US`) holding a Hebrew phrase: the phrase is
/// reversed as a segment of its own and the paragraph stays at the left.
#[test]
fn a_hebrew_phrase_in_a_left_to_right_paragraph_is_a_segment_of_its_own() {
    let (template, layout) = rich_in("en_US", "<p>ab \u{5D0}\u{5D1} \u{5D2}\u{5D3} cd</p>");
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "R").text,
        &[
            ("ab ", 0.0, false),
            ("\u{5D0}\u{5D1} \u{5D2}\u{5D3}", 15.0, true),
            (" cd", 40.0, false),
        ],
    );
}

/// Page 153: a draw that states no locale takes its container's, and one that states its own
/// keeps it.
#[test]
fn a_draw_takes_its_container_s_locale_unless_it_states_one() {
    let draw = |locale: &str| {
        format!(
            "<draw name=\"R\" w=\"1in\" h=\"1in\" {locale}><value><exData \
             contentType=\"text/html\"><body {XHTML}><p>ab</p></body></exData></value></draw>"
        )
    };
    let (template, layout) = laid_with("locale=\"ar_SA\"", &draw(""), "");
    directed_are(&named(&template, &layout, "R").text, &[("ab", 62.0, false)]);
    let (template, layout) = laid_with("locale=\"ar_SA\"", &draw("locale=\"en_US\""), "");
    directed_are(&named(&template, &layout, "R").text, &[("ab", 0.0, false)]);
}

/// Page 60: right to left, `justify` spreads every line but the last, whose initial flow
/// direction is right to left and which is therefore "right aligned"; page 59's blank regions lie
/// between the units in display order, the paragraph's first unit rightmost.
#[test]
fn page_60s_right_to_left_justify_spreads_from_the_right_and_right_aligns_the_last_line() {
    let (template, layout) = rich_in(
        "he_IL",
        "<p style=\"text-align:justify\">\u{5D0}\u{5D0} \u{5D1}\u{5D1} \u{5D2}\u{5D2} \
         \u{5D3}\u{5D3} \u{5D4}\u{5D4} \u{5D5}\u{5D5} \u{5D6}\u{5D6}</p>",
    );
    assert_eq!(layout.declined, []);
    directed_are(
        &named(&template, &layout, "R").text,
        &[
            ("\u{5D4}\u{5D4}", 0.0, true),
            ("\u{5D3}\u{5D3}", 15.5, true),
            ("\u{5D2}\u{5D2}", 31.0, true),
            ("\u{5D1}\u{5D1}", 46.5, true),
            ("\u{5D0}\u{5D0}", 62.0, true),
            ("\u{5D5}\u{5D5} \u{5D6}\u{5D6}", 72.0 - 25.0, true),
        ],
    );
}

/// Page 1219: right to left, a list's content is placed the list indent in from the right margin
/// and its tag left aligned the tag gap to the right of it. The tag "1." is ordered by UAX #9 in
/// a right-to-left paragraph, the digit (level 2) to the right of its period (level 1).
#[test]
fn page_1219s_right_to_left_list_is_mirrored() {
    let (template, layout) = rich_in("he_IL", "<ol><li>\u{5D0}\u{5D1}</li></ol>");
    assert_eq!(layout.declined, []);
    let content = 72.0 - 36.0;
    directed_are(
        &named(&template, &layout, "R").text,
        &[
            (".", content + 6.0, true),
            ("1", content + 11.0, false),
            ("\u{5D0}\u{5D1}", content - 10.0, true),
        ],
    );
}

/// A line that holds a tab is set from its margin in stored order (ADR 7869), which a
/// right-to-left paragraph does not ask for: it is declined by name rather than drawn reversed
/// or not at all.
#[test]
fn a_tab_in_right_to_left_rich_text_is_declined_by_name() {
    let (template, layout) = rich_in(
        "he_IL",
        "<p style=\"tab-interval:0.5in\">\u{5D0}<span style=\"xfa-tab-count:1\" />\u{5D1}</p>",
    );
    assert!(
        layout.declined.iter().any(|remark| remark
            .what
            .contains("holds a tab in text that flows right to left")),
        "{:?}",
        layout.declined
    );
    assert_eq!(named(&template, &layout, "R").text.len(), 2);
}

/// A style change inside a word leaves its letters in two runs, and each run carries its line's
/// text either side of it, which a host joining a cursive script's letters reads (ADR 8351); the
/// line's first run has nothing before it and its last nothing after.
#[test]
fn a_run_carries_its_line_s_text_either_side_of_it() {
    let (template, layout) = laid(&format!(
        "<draw name=\"D\" w=\"4in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body {XHTML}><p>sty<b>le</b>d text</p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let runs = &named(&template, &layout, "D").text;
    let neighbours: Vec<(&str, &str, &str)> = runs
        .iter()
        .map(|run| {
            (
                run.text.as_str(),
                run.neighbours.before.as_str(),
                run.neighbours.after.as_str(),
            )
        })
        .collect();
    assert_eq!(
        neighbours,
        [
            ("sty", "", "led text"),
            ("le", "sty", "d text"),
            ("d text", "style", "")
        ]
    );
}

/// Pages 1202 and 1204: a span's `letter-spacing` and `xfa-font-horizontal-scale` travel with its
/// run's font for the host to measure and draw with — 0.25em of the span's ten points is 2.5
/// points, 80% a factor of 0.8 — and the text around it states neither; a vertical scale and a
/// spacing by a share of a space travel the same way (ADRs 8375 and 8405).
#[test]
fn letter_spacing_and_a_horizontal_scale_travel_with_the_run() {
    let (template, layout) = laid(&format!(
        "<draw name=\"S\" w=\"4in\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p>a <span style=\"letter-spacing:0.25em; xfa-font-horizontal-scale:80%\">bc</span></p>\
         </body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let text = &named(&template, &layout, "S").text;
    let spaced = text
        .iter()
        .find(|run| run.text == "bc")
        .expect("the span's run");
    assert_eq!(spaced.font.letter_spacing, LetterSpacing::Points(2.5));
    assert!(near(spaced.font.horizontal_scale, 0.8));
    let plain = text
        .iter()
        .find(|run| run.text.starts_with('a'))
        .expect("the text before it");
    assert_eq!(plain.font.letter_spacing, LetterSpacing::Points(0.0));
    assert!(near(plain.font.horizontal_scale, 1.0));
    let (template, tall) = laid(&format!(
        "<draw name=\"T\" w=\"4in\"><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p><span style=\"xfa-font-vertical-scale:50%; letter-spacing:25%\">bc</span></p>\
         </body></exData></value></draw>"
    ));
    assert_eq!(tall.declined, []);
    let run = &named(&template, &tall, "T").text[0];
    assert!(near(run.font.vertical_scale, 0.5));
    assert_eq!(run.font.letter_spacing, LetterSpacing::OfSpace(0.25));
}

/// The container's `font` is the markup's root (pages 45 and 57): rich text that states no scale,
/// spacing or shift of its own is set in the `font` element's, which the host draws (ADR 8405),
/// and a span that states one overrides it.
#[test]
fn rich_text_inherits_its_container_fonts_scales_spacing_and_shift() {
    let (template, layout) = laid(&format!(
        "<draw name=\"S\" w=\"4in\"><font typeface=\"Helvetica\" size=\"10pt\" \
         fontHorizontalScale=\"90%\" fontVerticalScale=\"110\" letterSpacing=\"0.1em\" \
         baselineShift=\"-2pt\"/><value><exData contentType=\"text/html\"><body {XHTML}>\
         <p>a <span style=\"xfa-font-horizontal-scale:50%\">bc</span></p></body></exData>\
         </value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let text = &named(&template, &layout, "S").text;
    let first = text
        .iter()
        .find(|run| run.text.starts_with('a'))
        .expect("the text before the span");
    assert!(near(first.font.horizontal_scale, 0.9));
    assert!(near(first.font.vertical_scale, 1.1));
    assert_eq!(first.font.letter_spacing, LetterSpacing::Points(1.0));
    assert!(near(first.font.baseline_shift, -2.0));
    let span = text
        .iter()
        .find(|run| run.text == "bc")
        .expect("the span's run");
    assert!(near(span.font.horizontal_scale, 0.5));
    assert!(near(span.font.vertical_scale, 1.1));
}

/// Page 1206 recommends an `xfa-tab-count` span be empty and says what it contains "may be
/// discarded" (ADR 8517): a span holding no-break spaces after a tab to a stop at the far edge
/// adds nothing, so the line stays one line on the bottom of a `vAlign="bottom"` draw (40 tall, a
/// ten-point line's baseline 8 below its top) and its room before the stop is dots.
#[test]
fn a_tab_spans_content_is_discarded_and_sets_no_second_line() {
    let (template, layout) = laid(&format!(
        "<draw name=\"W\" w=\"100pt\" h=\"40pt\"><para vAlign=\"bottom\"/><value>\
         <exData contentType=\"text/html\"><body {XHTML}>\
         <p style=\"xfa-tab-stops:left leader(dots()) 100pt\">ab<span \
         style=\"xfa-tab-count:1\">&#160; &#160; x</span></p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "W");
    assert_eq!(draw.text.first().map(|run| run.text.as_str()), Some("ab"));
    for run in &draw.text {
        assert!(
            run.text == "ab" || run.text.chars().all(|c| c == '.'),
            "{run:?}"
        );
        assert!(near(run.baseline, 38.0), "{run:?}");
    }
}

/// A tab whose stop lies past the room with no text after it (ADR 8520): there is no unit to
/// start a new line for, so the text stays one line on the bottom of a `vAlign="bottom"` draw (40
/// tall, a ten-point line's baseline 8 below its top), its dots reaching to the stop.
#[test]
fn a_tab_past_the_room_with_nothing_after_it_starts_no_line() {
    let (template, layout) = laid(&format!(
        "<draw name=\"W\" w=\"100pt\" h=\"40pt\"><para vAlign=\"bottom\"/><value>\
         <exData contentType=\"text/html\"><body {XHTML}>\
         <p style=\"xfa-tab-stops:left leader(dots()) 101pt\">ab<span \
         style=\"xfa-tab-count:1\"/></p></body></exData></value></draw>"
    ));
    assert_eq!(layout.declined, []);
    let draw = named(&template, &layout, "W");
    assert_eq!(draw.text.first().map(|run| run.text.as_str()), Some("ab"));
    assert!(draw.text.len() > 1, "{:?}", draw.text);
    for run in &draw.text {
        assert!(
            run.text == "ab" || run.text.chars().all(|c| c == '.'),
            "{run:?}"
        );
        assert!(near(run.baseline, 38.0), "{run:?}");
    }
}

/// Page 708: an `exData` encloses "PCDATA that represents the actual data content of the
/// specified content type" (ADR 8521). Markup written as a CDATA section, or with its `<` and `>`
/// escaped, is character data whose characters are the `text/html` document, and is set as the
/// markup it spells; a span's bold reaches its run.
#[test]
fn an_ex_datas_character_data_is_its_documents_markup() {
    let (template, layout) = laid(
        "<draw name=\"C\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <![CDATA[<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>a <span \
         style=\"font-weight:bold\">b</span></p></body>]]></exData></value></draw>\
         <draw name=\"E\" y=\"1in\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         &lt;body xmlns=\"http://www.w3.org/1999/xhtml\"&gt;&lt;p&gt;c&lt;/p&gt;&lt;/body&gt;\
         </exData></value></draw>",
    );
    assert_eq!(layout.declined, []);
    let cdata = named(&template, &layout, "C");
    let runs: Vec<(&str, bool)> = cdata
        .text
        .iter()
        .map(|run| (run.text.as_str(), run.font.bold))
        .collect();
    assert_eq!(runs, [("a ", false), ("b", true)]);
    let escaped = named(&template, &layout, "E");
    let texts: Vec<&str> = escaped.text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(texts, ["c"]);
}
