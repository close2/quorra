//! Tables (XFA 3.3 pages 327–332), a paragraph's orphans and widows (pages 67, 291, 801 and
//! 803) and adhesion through a subform set (pages 357–358), a test per rule or example, each
//! expected value derived from the page it names, with the fixed-pitch host (a ten-point line is
//! ten points tall, a character five points wide).

use super::paginated::{area, block, content, on, one, paged, subform};
use super::{CM, IN, Layout, Node, Template, at, laid_xdp, near, sized};

/// Millimetres in points (page 37).
const MM: f64 = CM / 10.0;

/// `body` inside a positioned root subform `Root` whose one page area holds a content area at the
/// origin.
fn laid(body: &str) -> (Template, Layout) {
    laid_xdp(&format!(
        "<template><subform name=\"Root\"><pageSet><pageArea name=\"X\"><medium short=\"8.5in\" \
         long=\"11in\"/><contentArea w=\"8in\" h=\"10in\"/></pageArea></pageSet>{body}\
         </subform></template>"
    ))
}

/// A draw named `name`, `w` by `h`, after `attributes`.
fn cell(name: &str, w: &str, h: &str, attributes: &str) -> String {
    format!("<draw name=\"{name}\" w=\"{w}\" h=\"{h}\" {attributes}/>")
}

/// A row named `name` of `layout` holding `cells`.
fn row(name: &str, layout: &str, cells: &str) -> String {
    format!("<subform name=\"{name}\" layout=\"{layout}\">{cells}</subform>")
}

/// A table named `name` of `columns` holding `rows`.
fn table(name: &str, columns: &str, rows: &str) -> String {
    format!("<subform name=\"{name}\" layout=\"table\" columnWidths=\"{columns}\">{rows}</subform>")
}

/// The first page's one node named `name`.
fn node<'l>(template: &Template, layout: &'l Layout, name: &str) -> &'l Node {
    one(template, layout, 0, name)
}

/// Page 329, Example 8.49: each row's cells as tall as its tallest, each column as wide as its
/// stated width or, where `-1` or past the list, its widest cell; the rows one below another.
#[test]
fn example_8_49_aligns_the_cells_into_rows_and_columns() {
    let p = [
        cell("A", "0.5in", "0.2in", ""),
        cell("B", "1in", "0.4in", ""),
        cell("C", "0.3in", "0.1in", ""),
        cell("D", "0.6in", "0.5in", ""),
    ]
    .concat();
    let q = [
        cell("J", "2in", "0.3in", ""),
        cell("K", "0.8in", "0.2in", ""),
        cell("L", "0.4in", "0.6in", ""),
        cell("M", "0.9in", "0.1in", ""),
    ]
    .concat();
    let body = table(
        "T",
        "1in -1 25mm",
        &(row("P", "row", &p) + &row("Q", "row", &q)),
    );
    let (template, layout) = laid(&body);
    // Columns: 1in stated; -1 the wider of B and K; 25mm stated; past the list the wider of D
    // and M. Rows: P as tall as D, Q as tall as L.
    let starts = [0.0, IN, 2.0 * IN, 2.0 * IN + 25.0 * MM];
    let widths = [IN, IN, 25.0 * MM, 0.9 * IN];
    for (k, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
        let found = node(&template, &layout, name);
        at(found, starts[k], 0.0);
        sized(found, widths[k], 0.5 * IN);
    }
    for (k, name) in ["J", "K", "L", "M"].into_iter().enumerate() {
        let found = node(&template, &layout, name);
        at(found, starts[k], 0.5 * IN);
        sized(found, widths[k], 0.6 * IN);
    }
    sized(
        node(&template, &layout, "P"),
        2.9 * IN + 25.0 * MM,
        0.5 * IN,
    );
    sized(
        node(&template, &layout, "T"),
        2.9 * IN + 25.0 * MM,
        1.1 * IN,
    );
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Pages 330–331, Example 8.50: a cell spans `colSpan` columns, `-1` every one that remains, and
/// a cell after one of those is not displayed.
#[test]
fn example_8_50_a_cell_spans_its_columns() {
    let p = [
        cell("A", "0.2in", "0.2in", ""),
        cell("B", "0.2in", "0.2in", "colSpan=\"2\""),
        cell("C", "0.2in", "0.2in", ""),
        cell("D", "0.2in", "0.2in", ""),
    ]
    .concat();
    let q = [
        cell("J", "0.2in", "0.2in", "colSpan=\"2\""),
        cell("K", "0.2in", "0.2in", ""),
        cell("L", "0.2in", "0.2in", "colSpan=\"-1\""),
        cell("M", "0.2in", "0.2in", ""),
    ]
    .concat();
    let body = table(
        "T",
        "0.5in 0.5in 0.5in 25mm 0.6in",
        &(row("P", "row", &p) + &row("Q", "row", &q)),
    );
    let (template, layout) = laid(&body);
    let expect = [
        ("A", 0.0, 0.5 * IN),
        ("B", 0.5 * IN, IN),
        ("C", 1.5 * IN, 25.0 * MM),
        ("D", 1.5 * IN + 25.0 * MM, 0.6 * IN),
    ];
    for (name, x, w) in expect {
        let found = node(&template, &layout, name);
        at(found, x, 0.0);
        sized(found, w, 0.2 * IN);
    }
    let expect = [
        ("J", 0.0, IN),
        ("K", IN, 0.5 * IN),
        ("L", 1.5 * IN, 25.0 * MM + 0.6 * IN),
    ];
    for (name, x, w) in expect {
        let found = node(&template, &layout, name);
        at(found, x, 0.2 * IN);
        sized(found, w, 0.2 * IN);
    }
    // M follows L, which spans every remaining column.
    assert_eq!(on(&template, &layout, 0, "M").len(), 0);
}

/// Page 327 and Example 8.47: an `rl-row` lays its cells out right to left, its first cell in
/// the table's rightmost column.
#[test]
fn example_8_47_a_right_to_left_row_starts_at_the_right() {
    let cells = [
        cell("E", "0.1in", "0.1in", ""),
        cell("F", "0.1in", "0.1in", ""),
        cell("G", "0.1in", "0.1in", ""),
    ]
    .concat();
    let body = table("T", "20mm 1.2in 25.5pt", &row("R1", "rl-row", &cells));
    let (template, layout) = laid(&body);
    let width = 20.0 * MM + 1.2 * IN + 25.5;
    at(node(&template, &layout, "E"), width - 20.0 * MM, 0.0);
    at(
        node(&template, &layout, "F"),
        width - 20.0 * MM - 1.2 * IN,
        0.0,
    );
    at(node(&template, &layout, "G"), 0.0, 0.0);
    sized(node(&template, &layout, "F"), 1.2 * IN, 0.1 * IN);
}

/// Page 332 and Example 8.48: a member of a table that is not a row lies where a row would, and
/// it and its contents are not adjusted; the rows around it are aligned as though it were not
/// there.
#[test]
fn example_8_48_an_out_of_place_member_is_not_adjusted() {
    let first = row(
        "R1",
        "row",
        &(cell("A", "0.3in", "0.2in", "") + &cell("B", "0.4in", "0.1in", "")),
    );
    let loose = format!(
        "<subform name=\"S\" layout=\"position\">{}</subform>",
        cell("Z", "3in", "0.5in", "x=\"0.1in\"")
    );
    let second = row(
        "R2",
        "row",
        &(cell("C", "0.6in", "0.3in", "") + &cell("D", "0.2in", "0.3in", "")),
    );
    let (template, layout) = laid(&table("T", "", &[first, loose, second].concat()));
    // Columns: the wider of A and C, the wider of B and D; the loose member is none of them.
    at(node(&template, &layout, "S"), 0.0, 0.2 * IN);
    sized(node(&template, &layout, "S"), 3.1 * IN, 0.5 * IN);
    at(node(&template, &layout, "C"), 0.0, 0.7 * IN);
    at(node(&template, &layout, "D"), 0.6 * IN, 0.7 * IN);
    sized(node(&template, &layout, "B"), 0.4 * IN, 0.2 * IN);
}

/// Page 329: a row with fewer cells than the others leaves an empty region on its right, and is
/// as wide as the table.
#[test]
fn a_short_row_leaves_an_empty_region_on_its_right() {
    let long = row(
        "R1",
        "row",
        &(cell("A", "1in", "0.2in", "") + &cell("B", "2in", "0.2in", "")),
    );
    let short = row("R2", "row", &cell("C", "0.5in", "0.3in", ""));
    let (template, layout) = laid(&table("T", "", &(long + &short)));
    sized(node(&template, &layout, "C"), IN, 0.3 * IN);
    sized(node(&template, &layout, "R2"), 3.0 * IN, 0.3 * IN);
}

/// Page 332: a table nests in a cell of another, each aligned in its own columns.
#[test]
fn a_table_nests_in_a_cell() {
    let inner = table(
        "Inner",
        "",
        &(row("I1", "row", &cell("A", "0.5in", "0.1in", ""))
            + &row("I2", "row", &cell("B", "0.7in", "0.1in", ""))),
    );
    let outer = table(
        "Outer",
        "",
        &(row("O1", "row", &(inner + &cell("C", "0.2in", "0.4in", "")))
            + &row("O2", "row", &cell("D", "0.2in", "0.1in", ""))),
    );
    let (template, layout) = laid(&outer);
    // The inner table's column is as wide as B; it is the outer table's first cell, as tall as
    // C, the tallest of its row, and its column as wide as itself.
    sized(node(&template, &layout, "A"), 0.7 * IN, 0.1 * IN);
    sized(node(&template, &layout, "Inner"), 0.7 * IN, 0.4 * IN);
    at(node(&template, &layout, "C"), 0.7 * IN, 0.0);
    at(node(&template, &layout, "D"), 0.0, 0.4 * IN);
    sized(node(&template, &layout, "D"), 0.7 * IN, 0.1 * IN);
}

/// Page 327: a row exists only inside a table; one outside is declined by name and its cells
/// placed left to right at their natural sizes.
#[test]
fn a_row_outside_a_table_is_declined_by_name() {
    let body = row(
        "Loose",
        "row",
        &(cell("A", "0.5in", "0.1in", "") + &cell("B", "0.5in", "0.3in", "")),
    );
    let (template, layout) = laid(&body);
    at(node(&template, &layout, "B"), 0.5 * IN, 0.0);
    sized(node(&template, &layout, "A"), 0.5 * IN, 0.1 * IN);
    let declined: Vec<&str> = layout.declined.iter().map(|r| r.object.as_str()).collect();
    assert_eq!(declined, ["Loose"]);
}

/// Page 331: a column of no stated width that only spanning cells reach is left to the
/// implementation; this one warns by the table's name and makes it as wide as its widest single
/// cell, zero where it has none (ADR 7669).
#[test]
fn a_column_only_spanning_cells_reach_is_warned_of() {
    let body = table(
        "T",
        "1in",
        &(row("R1", "row", &cell("A", "2in", "0.1in", "colSpan=\"2\""))
            + &row("R2", "row", &cell("B", "0.5in", "0.1in", ""))),
    );
    let (template, layout) = laid(&body);
    sized(node(&template, &layout, "A"), IN, 0.1 * IN);
    let warned: Vec<&str> = layout.warned.iter().map(|r| r.object.as_str()).collect();
    assert_eq!(warned, ["T"]);
}

/// A `colSpan` is the file's to make as large as it likes, and page 330 gives the cell that many
/// columns: past the layout's resource bound the table is declined by name and the cells past the
/// bound are not laid out, rather than a column allotted for each.
#[test]
fn a_span_past_the_column_bound_is_declined_by_name() {
    let cells =
        cell("A", "0.2in", "0.2in", "colSpan=\"4000000000\"") + &cell("B", "0.2in", "0.2in", "");
    let (template, layout) = laid(&table("T", "1in", &row("R", "row", &cells)));
    // The first column is stated; the rest only A reaches, and are none wide (page 331).
    sized(node(&template, &layout, "A"), IN, 0.2 * IN);
    assert_eq!(on(&template, &layout, 0, "B").len(), 0);
    let declined: Vec<&str> = layout.declined.iter().map(|r| r.object.as_str()).collect();
    assert_eq!(declined, ["T"]);
}

/// A row of a table of one 1-inch column holding a `tb` cell of `count` one-inch blocks, its
/// name `name`, after the row's properties `keep`.
fn tall_row(name: &str, count: usize, keep: &str) -> String {
    let blocks: String = (0..count)
        .map(|k| block(&format!("{name}{k}"), "1in"))
        .collect();
    format!(
        "<subform name=\"{name}\" layout=\"row\">{keep}{}</subform>",
        subform(&format!("{name}Cell"), "", &blocks)
    )
}

/// Page 291: a row of a table is kept in one content area by default, so the second row, which
/// would split at the bottom of the first area, moves whole; a row that states `intact="none"`
/// splits like any subform.
#[test]
fn a_row_moves_whole_unless_it_may_split() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("4in")));
    let laid = |keep: &str| {
        let rows = tall_row("P", 3, "") + &tall_row("Q", 3, keep);
        paged(&set, &table("T", "1in", &rows))
    };
    let (template, kept) = laid("");
    assert_eq!(kept.pages.len(), 2);
    assert_eq!(on(&template, &kept, 0, "Q").len(), 0);
    assert!(near(one(&template, &kept, 1, "Q").extent.y, 0.0));
    let (template, split) = laid("<keep intact=\"none\"/>");
    assert!(near(one(&template, &split, 0, "Q0").extent.y, 3.0 * IN));
    assert!(near(one(&template, &split, 1, "Q1").extent.y, 0.0));
}

/// Page 332: a table may take a row as its overflow leader, which then opens each content area
/// the table continues into, its cells in the table's columns.
#[test]
fn a_header_row_leads_each_continuation_in_the_table_s_columns() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("2in")));
    let header = "<proto><subform name=\"H\" id=\"H_ID\" layout=\"row\">\
                  <draw name=\"HA\" w=\"0.2in\" h=\"0.5in\"/><draw name=\"HB\" w=\"0.2in\" \
                  h=\"0.5in\"/></subform></proto>";
    let body: String = (0..3)
        .map(|k| {
            row(
                &format!("R{k}"),
                "row",
                &(cell(&format!("A{k}"), "1.5in", "1in", "")
                    + &cell(&format!("B{k}"), "0.5in", "1in", "")),
            )
        })
        .collect();
    let table = format!(
        "<subform name=\"T\" layout=\"table\"><overflow leader=\"#H_ID\"/>{body}</subform>{header}"
    );
    let (template, layout) = paged(&set, &table);
    assert_eq!(layout.pages.len(), 2, "{:?}", layout.declined);
    let lead = one(&template, &layout, 1, "H");
    assert!(near(lead.extent.y, 0.0), "{:?}", lead.extent);
    // The header's cells lie in the table's columns: 1.5 inches, then half an inch.
    let hb = one(&template, &layout, 1, "HB");
    assert!(near(hb.extent.x, 1.5 * IN), "{:?}", hb.extent);
    assert!(near(hb.extent.w, 0.5 * IN), "{:?}", hb.extent);
    assert!(near(one(&template, &layout, 1, "R2").extent.y, 0.5 * IN));
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// A draw that may split, `lines` one-character lines of one paragraph, its `para` stating
/// `para`, after a block `above` tall.
fn paragraph(lines: usize, para: &str, above: &str) -> String {
    let text: Vec<String> = (0..lines).map(|n| n.to_string()).collect();
    format!(
        "{}<draw name=\"F\" w=\"2in\"><keep intact=\"none\"/><para {para}/><value><text>{}</text>\
         </value></draw>",
        block("Above", above),
        text.join("\n")
    )
}

/// A page area of two content areas, `first` and then `second` tall.
fn two_areas(first: &str, second: &str) -> String {
    let contents = format!(
        "<contentArea w=\"8in\" h=\"{first}\"/><contentArea y=\"5in\" w=\"8in\" h=\"{second}\"/>"
    );
    format!("<pageSet>{}</pageSet>", area("X", "", &contents))
}

/// Page 1192's orphans example: four lines with room for one leave a one-line orphan, which
/// `orphans="2"` forbids, so the paragraph is placed in the second content area; without it the
/// first line stays behind.
#[test]
fn orphans_keep_their_lines_together_above_a_split() {
    let set = two_areas("30pt", "1in");
    let (template, free) = paged(&set, &paragraph(4, "", "20pt"));
    assert_eq!(on(&template, &free, 0, "F").len(), 2);
    let (template, kept) = paged(&set, &paragraph(4, "orphans=\"2\"", "20pt"));
    let whole = one(&template, &kept, 0, "F");
    assert_eq!(whole.text.len(), 4);
    assert!(near(whole.extent.y, 5.0 * IN), "{:?}", whole.extent);
}

/// Page 1193's widows example: four lines with room for three leave a one-line widow, which
/// `widows="2"` forbids, so the third line is deferred and each content area holds two.
#[test]
fn widows_carry_their_lines_together_below_a_split() {
    let set = two_areas("30pt", "1in");
    let (template, free) = paged(&set, &paragraph(4, "", "0pt"));
    let parts = on(&template, &free, 0, "F");
    assert_eq!((parts[0].text.len(), parts[1].text.len()), (3, 1));
    let (template, kept) = paged(&set, &paragraph(4, "widows=\"2\"", "0pt"));
    let parts = on(&template, &kept, 0, "F");
    assert_eq!((parts[0].text.len(), parts[1].text.len()), (2, 2));
}

/// [`paragraph`] of four lines of rich text, its `p` styled `style`.
fn rich_paragraph(style: &str, para: &str, above: &str) -> String {
    format!(
        "{}<draw name=\"F\" w=\"2in\"><keep intact=\"none\"/><para {para}/><value>\
         <exData contentType=\"text/html\"><body xmlns=\"http://www.w3.org/1999/xhtml\">\
         <p style=\"{style}\">0<br/>1<br/>2<br/>3</p></body></exData></value></draw>",
        block("Above", above),
    )
}

/// Example 27.6 (page 1192), `orphans:2;widows:1`: "the orphan constraint forbids" the one line
/// the first region has room for, so the paragraph is placed in the second. Example 27.15 (page
/// 1197), `orphans:1;widows:2`: "the third line of text is deferred". The markup takes precedence
/// over the `para` (page 45), and is inherited from the body as CSS2 section 13.3.2 has it.
#[test]
fn a_rich_paragraphs_orphans_and_widows_govern_its_split() {
    let set = two_areas("30pt", "1in");
    let split = |style: &str, para: &str, above: &str| {
        let (template, laid) = paged(&set, &rich_paragraph(style, para, above));
        assert_eq!(laid.declined, [], "{style}");
        on(&template, &laid, 0, "F")
            .iter()
            .map(|part| part.text.len())
            .collect::<Vec<_>>()
    };
    assert_eq!(split("orphans:1;widows:1", "", "20pt"), [1, 3]);
    assert_eq!(split("orphans:2;widows:1", "", "20pt"), [4]);
    assert_eq!(split("", "orphans=\"2\"", "20pt"), [4]);
    assert_eq!(split("orphans:1", "orphans=\"2\"", "20pt"), [1, 3]);
    assert_eq!(split("orphans:1;widows:1", "", "0pt"), [3, 1]);
    assert_eq!(split("orphans:1;widows:2", "", "0pt"), [2, 2]);
}

/// `page-break-inside:avoid` (page 1193): "the paragraph is pushed back to the next page" rather
/// than broken between its lines.
#[test]
fn a_rich_paragraph_that_avoids_a_break_inside_is_kept_whole() {
    let (template, laid) = paged(
        &two_areas("30pt", "1in"),
        &rich_paragraph("page-break-inside:avoid", "", "0pt"),
    );
    assert_eq!(laid.declined, []);
    assert_eq!(one(&template, &laid, 0, "F").text.len(), 4);
}

/// Page 1193's emergency: where no region has room for a paragraph that avoids a break inside, the
/// constraint gives way and the text is all laid down, in regions that end.
#[test]
fn a_rich_paragraph_kept_whole_in_no_region_is_still_laid_down() {
    let (template, laid) = paged(
        &two_areas("20pt", "20pt"),
        &rich_paragraph("page-break-inside:avoid", "", "0pt"),
    );
    let lines: usize = (0..laid.pages.len())
        .flat_map(|page| on(&template, &laid, page, "F"))
        .map(|part| part.text.len())
        .sum();
    assert_eq!(lines, 4);
}

/// `page-break-before` and `page-break-after` (page 1193) are not carried out, and text that
/// states one other than `auto` says so, on a paragraph that holds nothing too.
#[test]
fn a_rich_paragraphs_page_break_is_declined_by_name() {
    let set = two_areas("30pt", "1in");
    for style in ["page-break-before:always", "page-break-after:avoid"] {
        let (_, laid) = paged(&set, &rich_paragraph(style, "", "0pt"));
        assert_eq!(laid.declined.len(), 1, "{style}: {:?}", laid.declined);
        assert!(laid.declined[0].what.contains("page-break"), "{style}");
    }
    let (_, laid) = paged(&set, &rich_paragraph("page-break-after:auto", "", "0pt"));
    assert_eq!(laid.declined, []);
}

/// Pages 801 and 803: an `orphans` or `widows` of zero, the default, is the same as one, so a
/// single line may stay behind or go ahead.
#[test]
fn an_orphans_or_widows_of_zero_is_one() {
    let set = two_areas("30pt", "1in");
    let (template, laid) = paged(&set, &paragraph(4, "orphans=\"0\" widows=\"1\"", "20pt"));
    let parts = on(&template, &laid, 0, "F");
    assert_eq!((parts[0].text.len(), parts[1].text.len()), (1, 3));
}

/// Pages 357–358, Example 9.18: a subform set is transparent to adhesion, so D, in a subform
/// set, adheres to C before it, and E to D. The cut at the bottom of the first content area falls
/// between D and E, and adhesion carries C, D and E together to the next page.
#[test]
fn example_9_18_adhesion_reaches_through_a_subform_set() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let adheres = "<keep previous=\"contentArea\"/>";
    let body = [
        block("Above", "8in"),
        subform("C", "", &block("CBlock", "1in")),
        format!(
            "<subformSet name=\"Set\">{}</subformSet>",
            subform("D", "", &format!("{adheres}{}", block("DBlock", "1in")))
        ),
        subform("E", "", &format!("{adheres}{}", block("EBlock", "1in"))),
    ]
    .concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(layout.pages.len(), 2);
    for (name, y) in [("C", 0.0), ("D", IN), ("E", 2.0 * IN)] {
        let found = one(&template, &layout, 1, name);
        assert!(near(found.extent.y, y), "{name}: {:?}", found.extent);
    }
}
