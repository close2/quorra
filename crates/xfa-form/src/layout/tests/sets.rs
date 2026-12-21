//! Subform sets — containers with no box of their own, laid out in their parent's (page 851) —
//! each expected value from the XFA 3.3 page it names.

use super::paginated::{area, block, content, name_of, on, paged, subform};
use super::{laid_with, named};

/// Pages 349 and 852: the members of an `unordered` set that match data "are copied first, in
/// data order. The rest are copied in template order", and are laid out as they are copied.
#[test]
fn an_unordered_set_is_laid_out_in_data_order() {
    let topping = |name: &str| {
        format!(
            "<subform name=\"{name}\" w=\"1in\" h=\"10pt\"><occur min=\"0\" max=\"1\"/>\
             <field name=\"kind\"/></subform>"
        )
    };
    let tops = |relation: &str| {
        let body = format!(
            "<subformSet relation=\"{relation}\">{}{}</subformSet>",
            topping("pepperoni"),
            topping("olives")
        );
        let data = "<A><olives><kind>green</kind></olives>\
                    <pepperoni><kind>mild</kind></pepperoni></A>";
        let (template, layout) = laid_with("layout=\"tb\"", &body, data);
        assert!(layout.declined.is_empty(), "{:?}", layout.declined);
        ["olives", "pepperoni"].map(|name| named(&template, &layout, name).extent.y)
    };
    assert_eq!(tops("unordered"), [0.0, 10.0]);
    assert_eq!(tops("ordered"), [10.0, 0.0]);
}

/// Page 314: "[a] subform or subform set may be associated with leaders and/or trailers", and
/// page 625 lists `subformSet` among a `bookend`'s parents: its leader before its members and its
/// trailer after them, in the flow the set lies in.
#[test]
fn a_subform_sets_bookend_is_laid_down_about_its_members() {
    let set = format!(
        "<pageSet>{}</pageSet><proto><subform name=\"H\" id=\"h\" w=\"1in\" h=\"5pt\"/>\
         <subform name=\"T\" id=\"t\" w=\"1in\" h=\"5pt\"/></proto>",
        area("P", "", &content("10in"))
    );
    let body = format!(
        "{}<subformSet><bookend leader=\"#h\" trailer=\"#t\"/><subform name=\"S\" w=\"1in\" \
         h=\"10pt\"><occur initial=\"2\" max=\"2\"/></subform></subformSet>{}",
        block("K", "20pt"),
        block("Z", "20pt")
    );
    let (template, layout) = paged(&set, &body);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    let tops: Vec<(&str, f64)> = layout.pages[0]
        .nodes
        .iter()
        .filter_map(|node| Some((name_of(&template, node)?, node.extent.y)))
        .filter(|&(name, _)| !matches!(name, "P" | "R"))
        .collect();
    assert_eq!(
        tops,
        [
            ("K", 0.0),
            ("H", 20.0),
            ("S", 25.0),
            ("S", 35.0),
            ("T", 45.0),
            ("Z", 50.0)
        ]
    );
}

/// Pages 320, 324 and 791: a subform set's `overflow` stands between its members and the subform
/// it lies in. A page that breaks among the set's members takes the set's leader, one that breaks
/// outside it the subform's own.
#[test]
fn a_subform_sets_overflow_leader_heads_the_pages_its_members_run_onto() {
    let set = format!(
        "<pageSet>{}</pageSet><proto><subform name=\"H\" id=\"h\" w=\"1in\" h=\"5pt\"/>\
         <subform name=\"O\" id=\"o\" w=\"1in\" h=\"5pt\"/></proto>",
        area("P", "", &content("50pt"))
    );
    let rows = subform("S", "", &block("B", "20pt"));
    let body = subform(
        "W",
        "",
        &format!(
            "<overflow leader=\"#o\"/><subformSet><overflow leader=\"#h\"/>{}</subformSet>{}",
            rows.repeat(4),
            block("K", "20pt").repeat(4)
        ),
    );
    let (template, layout) = paged(&set, &body);
    let heads: Vec<(usize, usize)> = (0..layout.pages.len())
        .map(|page| {
            (
                on(&template, &layout, page, "H").len(),
                on(&template, &layout, page, "O").len(),
            )
        })
        .collect();
    // Two rows a page: rows on pages one and two, blocks on three and four.
    assert_eq!(heads, [(0, 0), (1, 0), (0, 1), (0, 1)]);
}

/// Page 791's `target` on a subform set is where its members' overflow goes.
#[test]
fn a_subform_sets_overflow_target_is_followed() {
    let set = format!(
        "<pageSet>{}{}{}</pageSet>",
        area("P1", "", &format!("<occur max=\"1\"/>{}", content("50pt"))),
        area("P2", "", &format!("<occur max=\"1\"/>{}", content("50pt"))),
        area("P3", "id=\"p3\"", &content("50pt")),
    );
    let rows = subform("S", "", &block("B", "20pt")).repeat(4);
    let body = format!("<subformSet><overflow target=\"#p3\"/>{rows}</subformSet>");
    let (template, layout) = paged(&set, &body);
    let last = layout.pages.len() - 1;
    assert_eq!(name_of(&template, &layout.pages[last].nodes[0]), Some("P3"));
    assert_eq!(on(&template, &layout, last, "S").len(), 2);
}

/// Pages 280 and 327: an exclusion group that states no `layout` takes its container's, so as a
/// table row's cell it lays its fields left to right; the row it lies in is the table's own.
#[test]
fn an_exclusion_group_in_a_table_s_row_is_no_stray_row() {
    let button = |name: &str| {
        format!("<field name=\"{name}\"><ui><checkButton size=\"10pt\"/></ui></field>")
    };
    let body = format!(
        "<subform layout=\"table\"><subform layout=\"row\"><exclGroup name=\"G\">{}{}</exclGroup>\
         </subform></subform>",
        button("Yes"),
        button("No")
    );
    let (template, layout) = laid_with("layout=\"tb\"", &body, "");
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    let (yes, no) = (
        named(&template, &layout, "Yes").extent,
        named(&template, &layout, "No").extent,
    );
    assert_eq!(yes.y, no.y);
    assert!(no.x >= yes.right(), "{yes:?} {no:?}");
}
