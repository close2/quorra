//! Every expected data document below is XFA 3.3's own: a worked example's "written out as XML"
//! (pages 205–210), or a rule's sentence applied to the smallest template and data that exercise
//! it, each under its page.

use crate::config::{AdjustData, RecordRule, Records};
use crate::datasets::Datasets;
use crate::merge::{FormDom, MergeOptions};
use crate::template::Template;
use crate::xml::parse;

const OPEN: &str = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>";
const CLOSE: &str = "</xfa:data></xfa:datasets>";

/// Merges `template` (the inside of a `template` element) with `data` (the inside of
/// `xfa:data`) under `options`, and answers the form and the inside of `xfa:data` as the merge's
/// Data DOM writes it.
fn written_with(template: &str, data: &str, options: &MergeOptions) -> (FormDom, String) {
    let tree = parse(format!("<template>{template}</template>").as_bytes()).expect("XML");
    let template = Template::read(&tree, 0);
    let text = format!("{OPEN}{data}{CLOSE}");
    let tree = parse(text.as_bytes()).expect("XML");
    let datasets = Datasets::new(text, tree, 0);
    let form = FormDom::merge(&template, Some(&datasets), options).expect("merges");
    let written = datasets.written(&form).expect("writes");
    let inner = written
        .strip_prefix(OPEN)
        .and_then(|rest| rest.strip_suffix(CLOSE))
        .expect("the packet's frame is kept")
        .to_owned();
    (form, inner)
}

/// [`written_with`] under page 891's default, `adjustData` 1.
fn written(template: &str, data: &str) -> String {
    written_with(template, data, &MergeOptions::default()).1
}

/// Examples 4.65 (pages 203–205): the fields of an `address` subform the data has no group for
/// bind by ancestor match, and re-normalisation adds the group and moves them under it.
#[test]
fn example_4_65_an_address_group_is_added_and_its_values_moved() {
    let template = "<subform name=\"registration\"><field name=\"first\"/><field name=\"last\"/>\
         <subform name=\"address\"><field name=\"apt\"/><field name=\"street\"/>\
         <field name=\"city\"/><field name=\"country\"/><field name=\"postalcode\"/></subform>\
         </subform>";
    let data = "<registration><first>Jack</first><last>Spratt</last><apt></apt>\
         <street>99 Candlestick Lane</street><city>London</city><country>UK</country>\
         <postalcode>SW1</postalcode></registration>";
    assert_eq!(
        written(template, data),
        "<registration><first>Jack</first><last>Spratt</last><address><apt></apt>\
         <street>99 Candlestick Lane</street><city>London</city><country>UK</country>\
         <postalcode>SW1</postalcode></address></registration>"
    );
}

/// Example 4.66 (pages 206–207): "Re-normalization moves the data value into the data group." A
/// sibling match bound `C`, a peer of group `B`, to a field inside subform `B`.
#[test]
fn example_4_66_a_sibling_matched_value_moves_into_the_group() {
    let template = "<subform name=\"A\"><subform name=\"B\"><field name=\"C\"/>\
         <field name=\"D\"/></subform></subform>";
    assert_eq!(
        written(template, "<A><C>XY</C><B><D>AB</D></B></A>"),
        "<A><B><D>AB</D><C>XY</C></B></A>"
    );
}

/// Example 4.67 (pages 207–208): the moved value is appended after the group's own, which
/// reverses two like-named values, and page 208 says it does.
#[test]
fn example_4_67_a_move_reverses_two_like_named_values() {
    let template = "<subform name=\"A\"><subform name=\"B\"><field name=\"C\"/>\
         <field name=\"C\"/></subform></subform>";
    assert_eq!(
        written(template, "<A><C>XY</C><B><C>AB</C></B></A>"),
        "<A><B><C>AB</C><C>XY</C></B></A>"
    );
}

/// Example 4.68 (pages 208–209): "data group E is inserted and two values, B and D, are moved to
/// become children of the new group", the group after `C`.
#[test]
fn example_4_68_a_data_group_is_inserted() {
    let template = "<subform name=\"A\"><field name=\"C\"/><subform name=\"E\">\
         <field name=\"B\"/><field name=\"D\"/></subform></subform>";
    assert_eq!(
        written(template, "<A><B>XY</B><C>MN</C><D>PQ</D></A>"),
        "<A><C>MN</C><E><B>XY</B><D>PQ</D></E></A>"
    );
}

/// Example 4.69 (pages 209–210): a field the data holds no value for is given one "holding
/// default data", its template default, and the field keeps that default (page 182).
#[test]
fn example_4_69_a_missing_value_is_created_with_default_data() {
    let template = "<subform name=\"A\"><field name=\"B\"><value><text>PQ</text></value></field>\
         <field name=\"C\"/></subform>";
    let (form, inner) = written_with(template, "<A><C>XY</C></A>", &MergeOptions::default());
    assert_eq!(inner, "<A><C>XY</C><B>PQ</B></A>");
    let tree = parse(format!("<template>{template}</template>").as_bytes()).expect("XML");
    let outline = form.outline(&Template::read(&tree, 0));
    assert!(outline.contains("B[0] = \"PQ\""), "{outline}");
    assert_eq!(
        form.bound(),
        2,
        "step 4's node is not counted as the binding steps'"
    );
}

/// Page 891: with `adjustData` 0 the Data DOM is altered only by the nodes the template
/// explicitly references, so Example 4.68's data is written as read.
#[test]
fn page_891_adjust_data_0_leaves_the_data_as_bound() {
    let template = "<subform name=\"A\"><field name=\"C\"/><subform name=\"E\">\
         <field name=\"B\"/><field name=\"D\"/><field name=\"F\"/></subform></subform>";
    let data = "<A><B>XY</B><C>MN</C><D>PQ</D></A>";
    let options = MergeOptions {
        adjust_data: AdjustData::Leave,
        ..MergeOptions::default()
    };
    let (form, inner) = written_with(template, data, &options);
    assert_eq!(inner, data);
    assert!(form.declined().is_empty(), "{:?}", form.declined());
}

/// Page 891 lists `1` and `0` alone: other content re-normalises nothing and is declined by name.
#[test]
fn page_891_adjust_data_neither_1_nor_0_is_declined() {
    let template = "<subform name=\"A\"><subform name=\"B\"><field name=\"C\"/></subform>\
         </subform>";
    let data = "<A><C>XY</C><B/></A>";
    let options = MergeOptions {
        adjust_data: AdjustData::Unlisted("yes".to_owned()),
        ..MergeOptions::default()
    };
    let (form, inner) = written_with(template, data, &options);
    assert_eq!(inner, data);
    assert!(
        form.declined()
            .iter()
            .any(|d| d.reason.contains("adjustData") && d.reason.contains("page 891")),
        "{:?}",
        form.declined()
    );
}

/// Only what a match by name bound moves (pages 203–209): an explicit reference's node stays
/// where the reference names it (page 199), and a global value stays outside the record
/// (page 176).
#[test]
fn an_explicit_or_global_binding_is_not_moved() {
    let template = "<subform name=\"A\"><subform name=\"S\"><field name=\"N\"/>\
         <field name=\"R\"><bind match=\"dataRef\" ref=\"$record.Q\"/></field>\
         <field name=\"G\"><bind match=\"global\"/></field></subform></subform>";
    assert_eq!(
        written(template, "<A><N>n</N><Q>q</Q></A><G>g</G>"),
        "<A><Q>q</Q><S><N>n</N></S></A><G>g</G>"
    );
}

/// An attribute page 202's step 3 bound is its element's, and stays. The group left empty is marked as
/// one, since page 149 has an empty element loaded as a data value (ADR 9889).
#[test]
fn an_attribute_binding_is_not_moved() {
    let template = "<subform name=\"A\"><subform name=\"S\"><field name=\"apt\"/>\
         </subform><field name=\"street\"/></subform>";
    let data = "<A><street apt=\"2\">Lane</street></A>";
    assert_eq!(
        written(template, data),
        "<A><street apt=\"2\">Lane</street><S \
         xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\" xfa:dataNode=\"dataGroup\"></S></A>"
    );
}

/// Page 243: each record is re-normalised in its own pass, its nodes moved under its own groups.
#[test]
fn page_243_each_record_is_renormalised_in_its_own_pass() {
    let template = "<subform name=\"R\"><subform name=\"S\"><field name=\"X\"/></subform>\
         </subform>";
    let options = MergeOptions {
        records: Records {
            rule: RecordRule::Named("R".to_owned()),
            range: None,
        },
        ..MergeOptions::default()
    };
    let (form, inner) = written_with(template, "<D><R><X>1</X></R><R><X>2</X></R></D>", &options);
    assert_eq!(form.roots().len(), 2);
    assert_eq!(inner, "<D><R><S><X>1</X></S></R><R><S><X>2</X></S></R></D>");
}
