//! Nested page sets (XFA 3.3 pages 309–311): an ordered page set nested in an ordered one, their
//! occurrence limits forcing the return to the parent, and qualified page sets nested and
//! entered by a break — a test per example, each expected value derived from the page it names.

use super::paginated::{area, block, content, page_areas, paged};

/// A subform of two instances, each a block a content area tall, stating `inside`.
fn document(name: &str, inside: &str) -> String {
    format!(
        "<subform name=\"{name}\" layout=\"tb\"><occur min=\"2\" initial=\"2\"/>{inside}{}\
         </subform>",
        block(&format!("{name}1"), "5in")
    )
}

/// Pages 309–310, Example 8.31: page areas A, then the inner page set's B and C twice, then the
/// outer page set is exhausted and layout stops with content left, which page 300 warns of.
#[test]
fn example_8_31_nested_ordered_page_sets_return_to_their_parent() {
    let one = |name: &str, max: &str| {
        area(
            name,
            "",
            &format!("<occur max=\"{max}\"/>{}", content("10in")),
        )
    };
    let set = format!(
        "<pageSet name=\"outer\" relation=\"orderedOccurrence\"><occur max=\"1\"/>{}<pageSet \
         name=\"inner\" relation=\"orderedOccurrence\"><occur max=\"2\"/>{}{}</pageSet></pageSet>",
        one("A", "1"),
        one("B", "1"),
        one("C", "2"),
    );
    let body: String = (0..9).map(|k| block(&format!("K{k}"), "9in")).collect();
    let (template, layout) = paged(&set, &body);
    assert_eq!(
        page_areas(&template, &layout),
        ["A", "B", "C", "C", "B", "C", "C"]
    );
    assert!(
        layout
            .warned
            .iter()
            .any(|remark| remark.object == "R" && remark.what.contains("page 300")),
        "{:?}",
        layout.warned
    );
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Pages 310–311, Example 8.32: a break to a page area of a nested page set terminates the page
/// set the layout is in, whose last page is laid out again on its `last` page area, C; the
/// nested set then lays out D and, its content ending, its own last page on F.
#[test]
fn example_8_32_a_break_between_qualified_page_sets_terminates_the_first() {
    let page = |name: &str, attributes: &str| area(name, attributes, &content("5in"));
    let set = format!(
        "<pageSet relation=\"simplexPaginated\">{}{}{}<pageSet relation=\"duplexPaginated\">{}{}{}\
         </pageSet></pageSet>",
        page("A", "pagePosition=\"first\""),
        page("B", "pagePosition=\"rest\""),
        page("C", "pagePosition=\"last\""),
        page(
            "D",
            "id=\"Page2ID\" oddOrEven=\"odd\" pagePosition=\"first\""
        ),
        page("E", "pagePosition=\"rest\""),
        page("F", "pagePosition=\"last\""),
    );
    let body = document("DocumentSimplex", "")
        + &document(
            "DocumentDuplex",
            "<breakBefore targetType=\"pageArea\" target=\"#Page2ID\"/>",
        );
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["A", "C", "D", "F"]);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 310: a qualified page set may not be nested in an ordered one, nor the reverse; such a
/// page set is declined by name and not entered.
#[test]
fn a_qualified_page_set_in_an_ordered_one_is_declined() {
    let set = format!(
        "<pageSet>{}<pageSet name=\"N\" relation=\"simplexPaginated\">{}</pageSet></pageSet>",
        area("X", "", &content("10in")),
        area("Y", "", &content("10in")),
    );
    let (template, layout) = paged(&set, &block("K", "1in"));
    assert_eq!(page_areas(&template, &layout), ["X"]);
    assert!(
        layout.declined.iter().any(|remark| remark.object == "N"),
        "{:?}",
        layout.declined
    );
}
