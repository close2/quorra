//! Leaders and trailers (XFA 3.3 pages 314–326): a break's, a bookend's and an overflow's, each
//! placed where the pages put it, with its occurrence counts and the space it reserves — a test
//! per example, each expected value derived from the page it names, with the fixed-pitch host (a
//! line of the default ten-point font is ten points tall).

use super::paginated::{block, lines, on, one, page_areas, paged, subform};
use super::{IN, near};

/// A `proto` holding `items`.
fn proto(items: &str) -> String {
    format!("<proto>{items}</proto>")
}

/// A positioned leader or trailer subform named `name`, of the XML ID `id`, `h` tall, stating
/// `occur`.
fn piece(name: &str, id: &str, h: &str, occur: &str) -> String {
    format!("<subform name=\"{name}\" id=\"{id}\" w=\"2in\" h=\"{h}\">{occur}</subform>")
}

/// A page set of one page area of a letter-sized medium holding the content areas `areas`, each
/// a name, an XML ID, a top and a height.
fn sheet(areas: &[(&str, &str, &str, &str)]) -> String {
    let contents: String = areas
        .iter()
        .map(|(name, id, y, h)| {
            format!("<contentArea name=\"{name}\" id=\"{id}\" y=\"{y}\" w=\"8in\" h=\"{h}\"/>")
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "<pageSet><pageArea name=\"P\"><medium short=\"8.5in\" long=\"11in\"/>{contents}\
         </pageArea></pageSet>"
    )
}

/// Four content areas, each 100 points tall, 150 points apart.
fn four() -> String {
    sheet(&[
        ("A", "A_ID", "0pt", "100pt"),
        ("B", "B_ID", "150pt", "100pt"),
        ("C", "C_ID", "300pt", "100pt"),
        ("D", "D_ID", "450pt", "100pt"),
    ])
}

/// The tops of the nodes named `name` on the first page.
fn tops(template: &crate::template::Template, layout: &super::Layout, name: &str) -> Vec<f64> {
    on(template, layout, 0, name)
        .iter()
        .map(|node| node.extent.y)
        .collect()
}

/// Whether `got` holds `want`'s heights, in order.
fn at(got: &[f64], want: &[f64]) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(&a, &b)| near(a, b))
}

/// Page 315, Example 8.36: a before break's leader is laid down in the layout region before the
/// break, content area A, and its trailer in the one it goes to, B, ahead of the object's content.
#[test]
fn example_8_36_a_before_break_s_leader_and_trailer_surround_the_break() {
    let set = sheet(&[
        ("A", "A_ID", "0in", "3in"),
        ("B", "B_ID", "4in", "3in"),
        ("C", "C_ID", "8in", "3in"),
    ]);
    let body = subform(
        "D",
        "",
        &format!(
            "<breakBefore targetType=\"contentArea\" target=\"#B_ID\" leader=\"#Leader_ID\" \
             trailer=\"#Trailer_ID\"/>{}",
            block("D1", "1in")
        ),
    ) + &proto(
        &(piece("Leader", "Leader_ID", "0.5in", "")
            + &piece("Trailer", "Trailer_ID", "0.25in", "")),
    );
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["P"]);
    assert!(near(one(&template, &layout, 0, "Leader").extent.y, 0.0));
    assert!(near(
        one(&template, &layout, 0, "Trailer").extent.y,
        4.0 * IN
    ));
    assert!(near(one(&template, &layout, 0, "D1").extent.y, 4.25 * IN));
    assert!(layout.warned.is_empty(), "{:?}", layout.warned);
}

/// Page 316, Example 8.37: an after break's leader follows the object's content in its region,
/// B, and its trailer is laid down in the one the break goes to, C, though nothing follows.
#[test]
fn example_8_37_an_after_break_s_trailer_is_laid_down_with_nothing_after_it() {
    let set = sheet(&[
        ("A", "A_ID", "0in", "3in"),
        ("B", "B_ID", "4in", "3in"),
        ("C", "C_ID", "8in", "3in"),
    ]);
    let body = subform(
        "D",
        "",
        &format!(
            "<breakBefore targetType=\"contentArea\" target=\"#B_ID\"/><breakAfter \
             targetType=\"contentArea\" target=\"#C_ID\" leader=\"#Leader_ID\" \
             trailer=\"#Trailer_ID\"/>{}",
            block("D1", "1in")
        ),
    ) + &proto(
        &(piece("Leader", "Leader_ID", "0.5in", "")
            + &piece("Trailer", "Trailer_ID", "0.25in", "")),
    );
    let (template, layout) = paged(&set, &body);
    assert!(near(one(&template, &layout, 0, "D1").extent.y, 4.0 * IN));
    assert!(near(
        one(&template, &layout, 0, "Leader").extent.y,
        5.0 * IN
    ));
    assert!(near(
        one(&template, &layout, 0, "Trailer").extent.y,
        8.0 * IN
    ));
}

/// Pages 317–318, Example 8.38: a bookend leader is the subform's first content and its trailer
/// its last; split across content areas, the leader opens the first fragment, in A, and the
/// trailer closes the last, in F.
#[test]
fn example_8_38_bookends_bracket_a_subform_split_across_content_areas() {
    let set = sheet(&[("A", "A_ID", "0in", "3in"), ("F", "F_ID", "4in", "3in")]);
    let fields = [block("C", "1in"), block("D", "1in"), block("E", "1in")].concat();
    let body = subform(
        "B",
        "",
        &format!("<bookend leader=\"#Leader_ID\" trailer=\"#Trailer_ID\"/>{fields}"),
    ) + &proto(
        &(piece("Leader", "Leader_ID", "0.5in", "") + &piece("Trailer", "Trailer_ID", "0.5in", "")),
    );
    let (template, layout) = paged(&set, &body);
    assert!(near(one(&template, &layout, 0, "Leader").extent.y, 0.0));
    assert!(near(one(&template, &layout, 0, "C").extent.y, 0.5 * IN));
    assert!(near(one(&template, &layout, 0, "E").extent.y, 4.0 * IN));
    assert!(near(
        one(&template, &layout, 0, "Trailer").extent.y,
        5.0 * IN
    ));
}

/// Pages 319–320, Example 8.39: an overflow trailer closes the top fragment of the subform that
/// overflows, right below the top of the field split, with its space reserved in advance; an
/// overflow leader opens the bottom fragment in the next content area.
#[test]
fn example_8_39_overflow_leader_and_trailer_surround_the_split() {
    let set = sheet(&[("A", "A_ID", "0in", "72pt"), ("F", "F_ID", "2in", "2in")]);
    let fields = [lines("C", 2, ""), lines("D", 6, ""), lines("E", 1, "")].concat();
    let body = subform(
        "B",
        "",
        &format!("<overflow leader=\"#Leader_ID\" trailer=\"#Trailer_ID\"/>{fields}"),
    ) + &proto(
        &(piece("Leader", "Leader_ID", "10pt", "") + &piece("Trailer", "Trailer_ID", "10pt", "")),
    );
    let (template, layout) = paged(&set, &body);
    // 72 points less the trailer's 10 leave 62: D splits below its fourth line, at 60.
    assert!(near(one(&template, &layout, 0, "Trailer").extent.y, 60.0));
    assert!(near(
        one(&template, &layout, 0, "Leader").extent.y,
        2.0 * IN
    ));
    let d = on(&template, &layout, 0, "D");
    assert_eq!(d.len(), 2);
    assert!(near(d[1].extent.y, 2.0 * IN + 10.0), "{:?}", d[1].extent);
    assert!(near(
        one(&template, &layout, 0, "E").extent.y,
        2.0 * IN + 30.0
    ));
    // The trailer lies in the subform's top fragment, which grows to hold it.
    let b = on(&template, &layout, 0, "B");
    assert!(near(b[0].extent.bottom(), 70.0), "{:?}", b[0].extent);
}

/// Page 320, Example 8.40: the space reserved for the trailer forces an overflow that would not
/// otherwise have happened — D would fit A without it, and is moved whole to F.
#[test]
fn example_8_40_space_reserved_for_the_trailer_moves_what_would_have_fit() {
    let set = sheet(&[("A", "A_ID", "0in", "72pt"), ("F", "F_ID", "2in", "2in")]);
    let fields = [block("C", "18pt"), block("D", "45pt"), block("E", "18pt")].concat();
    let body = subform(
        "B",
        "",
        &format!("<overflow trailer=\"#Trailer_ID\"/>{fields}"),
    ) + &proto(&piece("Trailer", "Trailer_ID", "18pt", ""));
    let (template, layout) = paged(&set, &body);
    assert!(near(one(&template, &layout, 0, "Trailer").extent.y, 18.0));
    assert!(near(one(&template, &layout, 0, "D").extent.y, 2.0 * IN));
}

/// Pages 320–322, Example 8.41: the layout stops laying a leader or trailer down when its
/// maximum occurrence is spent — the trailer, of one, only in A; the leader, of two, in B and C.
#[test]
fn example_8_41_maximum_occurrences_end_the_leaders_and_trailers() {
    let body = subform(
        "E",
        "",
        &format!(
            "<overflow leader=\"#Leader_ID\" trailer=\"#Trailer_ID\"/>{}",
            lines("F", 35, "")
        ),
    ) + &proto(
        &(piece("Leader", "Leader_ID", "10pt", "<occur max=\"2\"/>")
            + &piece("Trailer", "Trailer_ID", "10pt", "<occur max=\"1\"/>")),
    );
    let (template, layout) = paged(&four(), &body);
    assert_eq!(page_areas(&template, &layout), ["P"]);
    assert!(at(&tops(&template, &layout, "Trailer"), &[90.0]));
    assert!(at(&tops(&template, &layout, "Leader"), &[150.0, 300.0]));
}

/// Pages 322–323, Example 8.42: an overflow trailer list is spent in order, each target until its
/// maximum, and a target spent is passed over: X in A, Y in B, nothing in C.
#[test]
fn example_8_42_a_trailer_list_is_spent_in_order() {
    let body = subform(
        "E",
        "",
        &format!(
            "<overflow trailer=\"#X_ID #Y_ID #X_ID\"/>{}",
            lines("F", 35, "")
        ),
    ) + &proto(
        &(piece("X", "X_ID", "10pt", "<occur max=\"1\"/>")
            + &piece("Y", "Y_ID", "10pt", "<occur max=\"1\"/>")),
    );
    let (template, layout) = paged(&four(), &body);
    assert!(at(&tops(&template, &layout, "X"), &[90.0]));
    // B's share is 90 to 180 of the galley; the trailer follows it, 150 + 90.
    assert!(at(&tops(&template, &layout, "Y"), &[240.0]));
}

/// Pages 323–324, Example 8.43: a subform that asserts a trailer of its own counts its own
/// occurrences — G lays X down in B though E's X is spent in A — and one that does not inherits
/// its parent's counts, so I's overflow from C lays nothing down.
#[test]
fn example_8_43_an_asserting_subform_counts_its_own_occurrences() {
    let g = subform(
        "G",
        "",
        &format!("<overflow trailer=\"#X_ID\"/>{}", lines("H", 8, "")),
    );
    let body = subform(
        "E",
        "",
        &format!(
            "<overflow trailer=\"#X_ID\"/>{}{g}{}",
            lines("F", 15, ""),
            lines("I", 10, "")
        ),
    ) + &proto(&piece("X", "X_ID", "10pt", "<occur max=\"1\"/>"));
    let (template, layout) = paged(&four(), &body);
    assert!(at(&tops(&template, &layout, "X"), &[90.0, 240.0]));
    assert_eq!(on(&template, &layout, 0, "I").len(), 2);
}

/// Page 325, Example 8.45: an overflow leader is inherited through a subform that does not
/// assert one, and an empty assertion stops the inheritance: P's overflow, in B, lays O's
/// leader down; Q's, in C, which asserts an empty leader, lays nothing down.
#[test]
fn example_8_45_an_empty_assertion_blocks_inheritance() {
    let c = subform(
        "C",
        "",
        &format!("<overflow leader=\"\"/>{}", lines("Q", 15, "")),
    );
    let b = subform("B", "", &format!("{}{c}", lines("P", 15, "")));
    let body = subform("O", "", &format!("<overflow leader=\"#L_ID\"/>{b}"))
        + &proto(&piece("L", "L_ID", "10pt", ""));
    let (template, layout) = paged(&four(), &body);
    assert!(at(&tops(&template, &layout, "L"), &[150.0]));
}

/// Pages 326–327, Example 8.46: bookend and overflow leaders and trailers combined, none with an
/// occurrence limit: the title before the first fragment of F, the source after its last, the
/// overflow trailer and leader wherever F flows across content areas.
#[test]
fn example_8_46_bookend_and_overflow_leaders_combine() {
    let body = subform(
        "E",
        "",
        &format!(
            "<bookend leader=\"#Title_ID\" trailer=\"#Source_ID\"/><overflow leader=\"#X_ID\" \
             trailer=\"#Y_ID\"/>{}",
            lines("F", 32, "")
        ),
    ) + &proto(
        &[
            piece("Title", "Title_ID", "10pt", ""),
            piece("Source", "Source_ID", "10pt", ""),
            piece("X", "X_ID", "10pt", ""),
            piece("Y", "Y_ID", "10pt", ""),
        ]
        .concat(),
    );
    let (template, layout) = paged(&four(), &body);
    assert_eq!(page_areas(&template, &layout), ["P"]);
    assert!(at(&tops(&template, &layout, "Title"), &[0.0]));
    assert!(at(&tops(&template, &layout, "Y"), &[90.0, 240.0, 390.0]));
    assert!(at(&tops(&template, &layout, "X"), &[150.0, 300.0, 450.0]));
    assert!(at(&tops(&template, &layout, "Source"), &[540.0]));
}

/// Page 324, Example 8.43's break target `A` is a SOM expression, evaluated in the context of the
/// subform it breaks (page 360): page 114's search finds the content area among the siblings of
/// the subform, through the nameless page set and page area, which page 94 makes transparent. A
/// named page area is not: from E, `C` then names nothing, which page 361 has warned of, and
/// `P.C` names the content area.
#[test]
fn example_8_43_a_break_target_named_by_a_som_expression() {
    let nameless = "<pageSet><pageArea><medium short=\"8.5in\" long=\"11in\"/><contentArea \
                    name=\"A\" w=\"8in\" h=\"100pt\"/><contentArea name=\"B\" y=\"150pt\" \
                    w=\"8in\" h=\"100pt\"/><contentArea name=\"C\" y=\"300pt\" w=\"8in\" \
                    h=\"100pt\"/></pageArea></pageSet>";
    let body = |target: &str| {
        subform(
            "E",
            "",
            &format!(
                "<breakBefore targetType=\"contentArea\" target=\"{target}\"/>{}",
                lines("F", 3, "")
            ),
        )
    };
    let (template, layout) = paged(nameless, &body("C"));
    assert!(at(&tops(&template, &layout, "F"), &[300.0]));
    assert!(layout.warned.is_empty() && layout.declined.is_empty());
    let (template, layout) = paged(&four(), &body("C"));
    assert!(at(&tops(&template, &layout, "F"), &[0.0]));
    assert!(layout.warned.iter().any(|r| r.what.contains("page 361")));
    let (template, layout) = paged(&four(), &body("P.C"));
    assert!(at(&tops(&template, &layout, "F"), &[300.0]));
    assert!(layout.warned.is_empty() && layout.declined.is_empty());
}

/// Pages 101 and 322: a leader named by a SOM expression whose index counts the instances of a
/// repeating subform — `Rows[1].Head`, the `Head` of `Rows`' second instance — is resolved over the
/// Form DOM's instances, which the template alone declines (ADR 8261), and laid down as the leader
/// of B; `Rows[2]`, past the two instances, names nothing and is warned of (page 323).
#[test]
fn a_leader_named_through_a_repeating_subform_s_instance() {
    let body = |leader: &str| {
        subform(
            "O",
            "",
            &format!(
                "<overflow leader=\"{leader}\"/><subform name=\"Rows\" layout=\"tb\"><occur \
                 initial=\"2\" max=\"-1\"/><subform name=\"Head\" w=\"2in\" h=\"10pt\"/>\
                 </subform>{}",
                lines("P", 15, "")
            ),
        )
    };
    let (template, layout) = paged(&four(), &body("Rows[1].Head"));
    assert!(at(&tops(&template, &layout, "Head"), &[0.0, 10.0, 150.0]));
    assert!(layout.warned.is_empty() && layout.declined.is_empty());
    let (template, layout) = paged(&four(), &body("Rows[2].Head"));
    assert!(at(&tops(&template, &layout, "Head"), &[0.0, 10.0]));
    assert!(layout.warned.iter().any(|r| r.what.contains("page 323")));
}

/// Page 322: an overflow leader named by a SOM expression, as a table names its header row, is
/// the subform the expression names from the subform that asserts it — here its own child Head,
/// laid down as its first content and again as the leader of B. One naming nothing is warned of,
/// as page 323 asks.
#[test]
fn an_overflow_leader_named_by_a_som_expression() {
    let body = |leader: &str| {
        subform(
            "O",
            "",
            &format!(
                "<overflow leader=\"{leader}\"/><subform name=\"Head\" w=\"2in\" \
                 h=\"10pt\"/>{}",
                lines("P", 15, "")
            ),
        )
    };
    let (template, layout) = paged(&four(), &body("Head"));
    assert!(at(&tops(&template, &layout, "Head"), &[0.0, 150.0]));
    assert!(layout.warned.is_empty() && layout.declined.is_empty());
    let (template, layout) = paged(&four(), &body("Nobody"));
    assert!(at(&tops(&template, &layout, "Head"), &[0.0]));
    assert!(layout.warned.iter().any(|r| r.what.contains("page 323")));
}
