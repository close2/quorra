//! The page an update adds is a template's by what it draws (ISO 32000-2 §12.7.7), so it may not
//! draw the template's octets as something else, or hang where the template was not compared.

use super::what_a_change_was::{after, permitted, refused};
use super::*;

/// The page tree node that gained page 9.
const NODE: (u32, &str) = (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>");

/// A page of `contents` under `parent`.
fn page(parent: u32, contents: &str) -> String {
    format!("<< /Type /Page /Parent {parent} 0 R /MediaBox [0 0 10 10] /Contents {contents} >>")
}

/// A stream of `data`, with `more` in its dictionary.
fn stream(data: &str, more: &str) -> String {
    format!(
        "<< /Length {} {more} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// A file certified over a template whose `/Contents` is `contents`, `streams` being the objects
/// from 7 on.
fn signed_over(contents: &str, streams: &[&str]) -> Vec<u8> {
    let template = TEMPLATE.replace("/Contents 7 0 R", &format!("/Contents {contents}"));
    let mut extra = vec![template.as_str()];
    extra.extend_from_slice(streams);
    signed_file_under(CATALOG_WITH_A_TEMPLATE, &extra)
}

/// **A stream that names a file is that file's content**, and the octets between its `stream` and
/// `endstream` are none of it.
///
/// > If this entry is present, the bytes between stream and endstream shall be ignored.
///
/// (ISO 32000-2 §7.3.8.2, Table 5, `/F`.)
#[test]
fn a_copy_that_names_an_external_file_is_not_the_templates_content() {
    let drawn = "0 0 10 10";
    let added = page(2, "10 0 R");
    let with = |more: &str| {
        let copy = stream(drawn, more);
        after(
            signed_over("7 0 R", &[&stream(drawn, "")]),
            &[NODE, (9, &added), (10, &copy)],
        )
    };
    permitted(&with(""), Modification::FormFilling);
    refused(&with("/F (other.txt)"), Modification::FormFilling);
}

/// **The same octets divided elsewhere are another content**: Table 31 has a page's streams read as
/// "concatenated with at least one white-space character added between the streams' data", so `1`
/// and `0` on either side of a division are two numbers, and `10` is one.
#[test]
fn a_copy_divided_at_another_octet_is_not_the_templates_content() {
    let (first, second) = (stream("0 0 1", ""), stream("0 9 9 re f", ""));
    let whole = stream("0 0 10 9 9 re f", "");
    let bytes = || signed_over("[7 0 R 8 0 R]", &[&first, &second]);
    let added = page(2, "[10 0 R 11 0 R]");
    permitted(
        &after(bytes(), &[NODE, (9, &added), (10, &first), (11, &second)]),
        Modification::FormFilling,
    );
    let joined = page(2, "10 0 R");
    refused(
        &after(bytes(), &[NODE, (9, &joined), (10, &whole)]),
        Modification::FormFilling,
    );
}

/// A filter belongs to the stream that states it, and the same one on the stream beside it reads
/// other octets.
#[test]
fn a_filter_on_another_of_the_streams_is_not_the_templates_content() {
    let hexadecimal = "/Filter /ASCIIHexDecode";
    let bytes = || {
        signed_over(
            "[7 0 R 8 0 R]",
            &[&stream("20>", hexadecimal), &stream("20>", "")],
        )
    };
    let added = page(2, "[10 0 R 11 0 R]");
    let with = |first: &str, second: &str| {
        let (first, second) = (stream("20>", first), stream("20>", second));
        after(bytes(), &[NODE, (9, &added), (10, &first), (11, &second)])
    };
    permitted(&with(hexadecimal, ""), Modification::FormFilling);
    refused(&with("", hexadecimal), Modification::FormFilling);
}

/// **A page gained hangs under the node that gained it.** Table 31 has `/Parent` be "[t]he page
/// tree node that is the immediate parent of this page object", and what the page inherits is read
/// there: one that names another node was compared under that one's boxes and resources.
#[test]
fn a_page_that_names_another_parent_is_not_one_the_node_gained() {
    let with = |parent: u32| {
        let added = page(parent, "7 0 R");
        after(
            signed_over(
                "7 0 R",
                &[TEMPLATE_CONTENT, "<< /Type /Pages /Count 0 /Kids [] >>"],
            ),
            &[NODE, (9, &added)],
        )
    };
    permitted(&with(2), Modification::FormFilling);
    refused(&with(8), Modification::FormFilling);
}

/// Table 30's `/Count` is the number of the node's pages, so a page added adds one to it. A count
/// that says otherwise tells a reader of pages that are not there, or hides some that are.
#[test]
fn a_count_that_does_not_grow_by_the_pages_added_is_a_change_of_its_own() {
    let added = page(2, "7 0 R");
    let with = |count: i32| {
        let node = NODE.1.replace("/Count 2", &format!("/Count {count}"));
        after(
            signed_over("7 0 R", &[TEMPLATE_CONTENT]),
            &[(2, &node), (9, &added)],
        )
    };
    permitted(&with(2), Modification::FormFilling);
    for count in [0, 1, 3, -2] {
        refused(&with(count), Modification::FormFilling);
    }
}

/// **A page written in `/Kids` itself is a page all the same.** Table 30 has the array be of
/// "indirect references to the immediate children of this node", and a reader that shows a
/// dictionary standing there shows a page nobody compared with any template.
#[test]
fn a_page_written_in_the_node_itself_is_not_an_instantiated_one() {
    let direct = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [<< /Type /Annot \
                  /Subtype /FreeText /Rect [0 0 9 9] /DA (/F0 9 Tf) /Contents (Paid) >>] >>";
    let added = page(2, "7 0 R");
    let with = |count: u32, kids: &str| {
        let node = format!("<< /Type /Pages /Count {count} /Kids [{kids}] >>");
        after(
            signed_over("7 0 R", &[TEMPLATE_CONTENT]),
            &[(2, &node), (9, &added)],
        )
    };
    permitted(&with(2, "3 0 R 9 0 R"), Modification::FormFilling);
    for count in [2, 3] {
        for kids in [
            format!("{direct} 3 0 R 9 0 R"),
            format!("3 0 R 9 0 R {direct}"),
            "3 0 R 9 0 R null".to_owned(),
        ] {
            let comparison = with(count, &kids);
            refused(&comparison, Modification::FormFilling);
            refused(&comparison, Modification::FormFillingAndAnnotation);
        }
    }
}

/// A node that held such a page when it was signed holds it still, and one that says something else
/// has changed.
#[test]
fn a_page_the_signed_node_wrote_itself_is_compared_by_what_it_says() {
    let direct = |shown: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents {shown} >>")
    };
    let added = page(2, "7 0 R");
    let with = |count: u32, kids: &str| {
        let bytes = signed_file_over(
            CATALOG_WITH_A_TEMPLATE,
            &format!(
                "<< /Type /Pages /Count 2 /Kids [3 0 R {}] >>",
                direct("8 0 R")
            ),
            SIGNATURE,
            &[TEMPLATE, TEMPLATE_CONTENT, &stream("1 1 9 9 re f", "")],
        );
        let node = format!("<< /Type /Pages /Count {count} /Kids [{kids}] >>");
        after(bytes, &[(2, &node), (9, &added)])
    };
    let (same, other) = (direct("8 0 R"), direct("7 0 R"));
    permitted(
        &with(3, &format!("3 0 R {same} 9 0 R")),
        Modification::FormFilling,
    );
    refused(
        &with(3, &format!("3 0 R {other} 9 0 R")),
        Modification::FormFilling,
    );
    refused(&with(3, "3 0 R 9 0 R"), Modification::FormFilling);
}
